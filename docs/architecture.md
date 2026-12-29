# Architecture

Tauri 2 backend ↔ React 19 frontend over an IPC bridge. The agent CLI runs in a real PTY; React mirrors state through Jotai atoms fed by hook events and transcript watchers.

## Stack

### Backend (Rust via Tauri)
- **Tauri 2.11** — desktop runtime + IPC bridge
- **tokio** — multi-threaded async runtime
- **portable-pty** — PTY session management
- **wezterm-term + termwiz** — VT emulator, pinned to the 2024-02-03 wezterm tag
- **rusqlite** — bundled SQLite for sessions, annotations, panel geometry
- **notify** + **notify-debouncer-full** — inotify file watching
- **clap** — `nergal hook` subcommands
- **tracing** + **tracing-subscriber** — structured logging
- **reqwest** + **eventsource-stream** — OpenCode SSE adapter
- **bitflags** + **async-trait** + **dashmap** + **parking_lot** — agent registry

### Frontend (React in WebView)
- **React 19** + **TypeScript 7**
- **Vite 8** + **pnpm 10**
- **Jotai** — atomic state; shared `appStore` in `stores/jotaiStore.ts` so React Provider and imperative handlers see the same store
- **TailwindCSS 4** + **shadcn/ui** + **@base-ui/react** primitives
- **CodeMirror 6** — file editor + conflict-resolution merged pane
- **react-markdown** + **remark-gfm** + custom `AnnotatableMarkdownView` (no MDXEditor)
- **@xyflow/react** — DAG view in the activity drawer
- **web-highlighter** — annotation overlays

## File tree

```
src/                              # React frontend
├── main.tsx · App.tsx
├── components/
│   ├── layout/    # Workspace, TopBar, Sidebar, RightPanel, StatusBar
│   ├── terminal/  # canvas TerminalManager + terminalService + glyph atlas
│   ├── editor/    # CodeMirror 6 wrapper
│   ├── plan/      # PlanPanel + AnnotatableMarkdownView
│   ├── spec/      # SpecPanel (OpenSpec artifacts)
│   ├── tasks/ · activity/ · session/
│   ├── git/       # GitPanel + chips/ (Files, History, Stashes, PRs, Conflicts, Branches) + PrViewer (Diff view) + PrGuide (Guide view, with PrGuideSection + PrGuideDescription) + PrDiffRow + ConflictsPanel + ShipDialog
│   ├── files/ · panel/ · zen/ · command/
│   ├── ui/ · settings/
├── stores/        # Jotai atoms — workspace, rightPanel, hooks, shortcuts,
│                  # plan, tasks, git, annotations, conflict, ship, zenMode,
│                  # layout, files, activity, askUser, toast, session, config,
│                  # agent, prGuide (guide per pull request, its run and view)
├── hooks/ · lib/    # lib/prDiff (PR diff parser), lib/prGuide (chunk sorting, pages, place and marks by content, Diff view lookup), lib/generatedFiles

src-tauri/src/                    # Rust backend
├── main.rs        # CLI entry (clap)
├── lib.rs         # Tauri builder + setup
├── commands.rs    # ~110 invoke handlers
│                  # commands/pr_guide.rs: the PR review guide (reads with gh, bounds the model input)
├── mcp/summary/   # AI summaries; isolated.rs: one tool-free prompt over untrusted text, with consent,
│                  # shared by markdown translation and the PR guide
├── pty.rs · worktree.rs · db.rs · config.rs · setup.rs · models.rs
├── plan_state.rs  # FIFO state for blocking hooks
├── hooks/         # cli.rs, server.rs, events.rs, state.rs
├── agents/        # AgentAdapter trait + claude_code/ codex/ opencode/ pi/
├── openspec.rs · tasks/ · browser.rs
├── browser_webview/  # raw WebKit page views for the browser panel (Linux), pure registry + `ChildHost` seam
└── terminal/      # session, emitter, differ, input, transcript_parser, program_status, write_queue,
                   # image_fetch, kitty_gate, kitty_apc, kitty_placeholder, kitty_virtual
```

## Communication patterns

1. **Frontend → Backend**: `invoke<T>(command, args)` over Tauri IPC.
2. **Backend → Frontend**: Tauri `emit()` events (async).
3. **State sync**: Jotai atoms; `setupHookListeners()` translates Tauri events into atom updates.
4. **Terminal**: each session parses its PTY bytes with its own termwiz parser, passes kitty graphics actions through `KittyGate` (a typed allowlist with lifetime caps and a stack depth cap) and applies the actions to `wezterm-term` with `perform_actions` (a second vtparse parser, `KittyKeyReader`, recovers the `U` and `q` keys termwiz drops; `U=1` images never reach the emulator but live in `VirtualImages` under their own live budget, Unicode placeholder cells resolve to image runs in `grid_snapshot`, a valid direct kitty query is answered through the same write queue, and every PTY gets `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` while kitty and the answer are on, because Claude Code accepts kitty graphics only from terminals on its own list; clippy's `disallowed-methods` forbids `Terminal::advance_bytes`); an emitter coalesces deltas at ~8 ms and sends them over a per-terminal `tauri::ipc::Channel` the frontend attaches with `terminal_attach` (never an app-wide event: broadcast emits are eval'd per webview listener and froze the webview over long sessions). A pre-scan (`program_status`) reads Claude Code's OSC 7501 sequences before the session parses a chunk, and wezterm's answers plus the 7501 reply go through one per-PTY write queue (`write_queue`). The canvas renders only changed rows via a glyph atlas and sends keystrokes through `invoke("terminal_input")`.
5. **Terminal alerts**: `TerminalSession::advance_bytes` feeds every parsed OSC action to a per-terminal `AlertRelay` (`terminal/alerts.rs`), which reads OSC 9 / 777 / 99 toasts and OSC 9;4 progress, while BEL arrives through the wezterm-term alert handler. Limits are applied at drain time with a trailing edge (toasts 2 s, bells 1 s, progress 100 ms). A pump thread per PTY (`spawn_alert_pump` in `pty.rs`) drains the relay and emits `terminal:alert` and `terminal:progress`, which `setupHookListeners()` turns into the `program` notification kind, the row bell glow and the progress bars. The reader thread closes the relay at EOF so held alerts flush and the progress bar is removed.
6. **Agent control (`nergal ctl`)**: the CLI sends the `nergal/ctl` JSON-RPC method over the MCP socket, with its session id as the hint on `initialize` (the MCP shim injects it into every request). On this CLI transport only, a request whose params carry `notices: true` gets a `nergal/ctl-notice` frame (no `id`; `kind: confirmation`, `timeout_secs`) before the answer when a dialog opens, and the CLI prints it on stderr; an older CLI and the MCP shim read one frame per request and never get it. The daemon resolves and labels the caller, then `ctl::execute` runs one pipeline: registry lookup, schema validation, `authorize::decide` (the `agent_control` switches and the destructive-command dialog unless free mode is on), then either a backend executor or a webview round trip (`ctl:request` event emitted only to the `main` webview and answered through the `ctl_respond` command, which only accepts it). Every call is written to `agent_activity` and emitted as `ctl:activity`; config writes go through `Config::update`, which emits `config:changed`. `ctl/coverage.rs` is the ledger that keeps every Tauri command and shortcut classified. Agents reach the same pipeline through the MCP tools `ctl` and `ctl_help` (transport `mcp`, 120 s call budget; `mcp/shim.rs` opens one daemon connection per request, at most 4 in flight, so a pending dialog does not hold up the next tool call; a fifth request waits in the shim and the wait is taken off its call budget). Commands are declared in `ctl/registry.rs` with their argument schemas in `ctl/registry_args.rs`; `ctl/precheck.rs` decides per call whether input escalates and builds the confirm-dialog detail lines, and `ctl/commands/{session_ops,workspace,worktree,layout,ui_actions}.rs` hold the executors (`common.rs` shares their helpers). The `nergal` agent skill is written to the Claude Code and Codex skill directories by `agent_skill.rs` while agent control is on.
7. **Domain refresh**: a ctl command that changes git, tasks, annotations, plans or branches emits `ctl:domain-changed` (`{domain, session_id?, workspace_id?, cleared?}`, from `ctl/commands/git_files/mod.rs` `emit_domain`) so the open panel refetches through its existing Tauri command instead of showing stale rows; a failed command emits nothing. The git, file, plan, annotation, task and OpenSpec executors live in `ctl/commands/git_files/` and run their blocking work through `ctl/commands/blocking.rs` (two permit pools, a 60 s read limit, effects never abandoned); `ctl/confine.rs` keeps file commands out of Nergal's own directories, `.git` and agent config.

   **Integrations slice (`ctl/commands/integrations/`)**: the Linear, Obsidian, scratchpad, summary, agent, hooks, updater, browser and cross-session commands (102 public rows in `rows.rs`, one internal frontend row) reach the outside world only through `ports.rs`: `IntegrationPorts` holds the Linear API client, the HTTP fetch, the process and Docker lookups, the secret store, the file paths, the PTY paste and the app handle, so tests swap every one for a fake (`ports_fakes.rs`) and never touch the real keyring, network or home folder. `app_ports.rs` is the production wiring; the Linear port builds its client per call from the active workspace, and the secret store routes `linear-token::<org>` accounts through the keyring-plus-fallback-file store. Linear writes go through `linear/write_cores.rs` and `closure.rs` (`run_gated`), the same cores the Tauri commands call, so a state, assignee or cycle write records its provisional `WritebackRegistry` entry before the request and clears it on failure; a comment or close-out issues and consumes its confirmation token inside the call, so no token reaches a result, a dialog or the log. Vault paths go through `integrations/vault.rs` (`check_root`, `resolve`) and Linear vault notes through `linear/vault_notes.rs`; results are snake_case: a view with a multi-word field gets its own output DTO with `From` (`IssueDto`, `StateDto`, `WorkspaceDto` in `linear_common.rs`, `NoteDto` in `linear_vault.rs`), while `linear.teams`, `linear.projects` and `linear.cycles` serialize their views as they are because every field is one word; no generic key transform runs, so map keys such as a repo path are never rewritten. An Allow is bound to what the dialog showed: the precheck of `linear.comment`, `linear.close-out`, `linear.send-issue` and `linear.spawn-worktree` returns the resolved issue, the composed block or the active workspace in `PrecheckOutcome.pin`, and the executor uses that pin (a workspace switch in between returns `changed`). `linear.vault-*` notes resolve through `vault::resolve` and `linear.vault-write` writes through `fs_guard::replace_without_symlinks`. Masking: `ctl/redact.rs` replaces arguments whose name has a `key`, `token`, `secret` or `password` segment (`api_key`, `client_secret`, `db_password`) with `***` in the dialog and the activity log, a whole text argument (`text`, `comment`, `body`, `content`) shows as a length placeholder in the dialog body and as one uncut block detail line, and `mask_text` turns the home folder into `~` and masks credential shapes in diagnostics and logs.

8. **Claude artifacts**: the Artifacts panel calls `list_published_artifacts` on mount, when a turn or a subagent ends and when a session starts; the backend parses the publishes from the transcripts of the conversation chain on demand (`agents/claude_code/artifacts.rs`), and `read_published_artifact` takes an artifact id, never a path. An index in SQLite (`session_conversations`, `session_publishes`) keeps what earlier conversations of the session published. It is written at three moments: the panel lists the session, the session leaves a conversation (`SessionStart`) and a conversation ends (`SessionEnd`).

9. **Browser pages**: on Linux each browser tab is a raw `webkit2gtk::WebView` owned by the Rust GTK host (`browser_webview/layout_linux.rs`), placed in its own `gtk::Fixed` inside a `gtk::Overlay` around the main webview. It is not a Tauri webview, so a page gets no Tauri IPC. The frontend (`BrowserHost` with `useBrowserChildViews`) reads the rectangle of the transparent `WebviewSlot`, scans for overlays that cover it, and pushes `browser_webview_set_state` (rectangle, visibility and a per-tab sequence number, only on change). Pages are opened lazily on first show and only hidden when the host unmounts or the session changes; `browserCloseTabAction` and the session prune hook close them. The backend emits `browser:page-event`, `browser:child-key`, `browser:new-window` and `browser:download-blocked`. Agent access (the "Agent access" toolbar toggle, `leader k` stop) lives in `stores/browserAgent.ts`: the backend owns the permission and sends `browser:agent-state`, the frontend pushes a tab mirror with `browser_agent_view_set` from a store subscription (`startMirrorPush`, microtask-coalesced, no mounted component) and opens agent popups on `browser:agent-new-window`. Where the native path is unsupported or creation fails, the tab falls back to the sandboxed `<iframe>` (`BrowserIframeView`). Interaction rules: `docs/patterns.md` §16 and `docs/shortcuts.md`.

## Event flow

1. Agent CLI runs inside a PTY spawned by the app.
2. The CLI's hooks (async) write events to the hook socket (`hook.sock` in the per-user IPC dir — see `docs/hooks.md`) via `nergal hook send`.
3. The app listens on the socket and watches transcript files via inotify.
4. Events flow through tokio channels → Tauri `emit()` → Jotai atom updates.
5. React components re-render on atom changes.

## Tauri upgrades: browser pages

The browser panel depends on tauri internals that can change in any minor release. Every bump of `tauri`, `tauri-runtime-wry` or `wry` re-checks these items before it merges (tauri 2.13 and wry 0.58 move to GTK bindings 0.19 and `webkit2gtk` 3, so taking them is a port of this seam, not a bump):

- `unstable` stays in `[dependencies] tauri`. With it the main webview is built as a window child, and tauri's undecorated resize handler (`tauri-runtime-wry/src/undecorated_resizing.rs`) is attached only to window-content webviews. Up to tauri 2.11 that handler unwrapped `parent().parent()` as a `gtk::Window`, which aborted the app on the first left click because the host sits inside our `gtk::Overlay`; 2.12 resolves the toplevel instead. Running without the feature is untested. A guard test fails if `unstable` leaves the dependency.
- `webkit2gtk` in `src-tauri/Cargo.toml` matches the version wry uses (see `Cargo.lock`), so the app links one WebKit build.
- Pages stay raw WebKit views. Tauri injects its IPC into every webview it creates, and `plugin:__TAURI_CHANNEL__|fetch` skips the ACL (`tauri/src/webview/mod.rs`, marked for removal in tauri v3). If a release removes that exemption or adds per-webview IPC opt-out, re-evaluate `add_child`. If a release fixes child bounds on Linux, re-evaluate the overlay shim.
- Walk after the bump: open a page, click and type in it, drag a window edge, and check that `window.__TAURI_INTERNALS__` is undefined in the page's console.

Design record: `openspec/changes/browser-child-webview/design.md` (Revisions 2 and 3), archived with the change.

## Release profile

```toml
[profile.release]
lto = true
codegen-units = 1
panic = "abort"
strip = true
```
