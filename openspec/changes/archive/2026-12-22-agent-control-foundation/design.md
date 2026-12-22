## Context

Nergal exposes three agent-facing surfaces today. The hook socket is fire-and-forget and carries one control op (`rescan_agents`). The MCP daemon on its own socket answers 15 tools with request/response and per-connection caller identity; the state-changing tools only queue a request behind a human gate. Everything else a person does in Nergal is a Tauri command (277 in the invoke handler list) or frontend-only Jotai state (workspaces, panes, tabs, right-panel views, zen, quake). The config is read from disk on every backend call, but the frontend reads it once at startup. A backend write is invisible until a restart, and the next full Settings save overwrites it with the stale copy. Every config writer today loads, changes and saves the whole config with no lock, so two writers can silently undo each other.

The user decided (2026-12-09): an agent controls all of Nergal from the CLI; a Settings switch "Agent control", off by default, that an agent may turn on only through an explicit, logged and toasted `ctl` call; a second switch where off means destructive actions ask the user and on means free mode; an always-on activity log with a right-panel view and a toast that links to it; same-user external terminals may use `nergal ctl`. FRI-679 is XL; this change is sub-issue 1 of the split in the work folder. Later sub-issues add commands domain by domain on top of this foundation.

## Goals / Non-Goals

**Goals:**
- One command registry that the CLI help, the daemon dispatch, the frontend handlers and the coverage ledger all read.
- `nergal ctl` over the existing MCP socket, with caller identity, JSON envelopes and stable exit codes.
- A backend→frontend request/response bridge for commands that change UI state.
- The two switches, the confirmation dialog, the activity log, its toast and its view.
- `config:changed` plus changed-keys saves, so backend writes and the UI never diverge, and one locked write path so writers cannot undo each other.
- First commands: settings (incl. theme), workspace and session listing, worktree session creation with its first prompt, session open and close.
- Auto-approval of agent worktree requests while agent control is on, bounded by caps.

**Non-Goals:**
- Commands for git, ship/PR, plans, Linear, Obsidian, browser, scratchpad, panes and right-panel layout (sub-issues 2–4).
- MCP tool exposure of the registry and the agent skill (sub-issue 2).
- A hard boundary against an agent of the same user. The uid wall stays the only hard boundary (see Security model).
- ClickUp (frozen) and Windows/macOS work (frozen; new seams stay `cfg`-gated with stubs).

## Architecture

```mermaid
flowchart LR
  subgraph Callers["Callers (same uid)"]
    A1["agent in a Nergal PTY<br/>nergal ctl ..."]
    A2["external terminal<br/>nergal ctl ..."]
    A3["agent MCP tool<br/>create_worktree_session"]
  end
  subgraph Daemon["MCP daemon (mcp.sock)"]
    U["uid wall + ConnIdentity + caller label"]
    D["dispatch: nergal/ctl"]
    CW["close watch (cancel token)"]
    G["authorize: switch, destructive, free mode"]
    CG["ConfirmGate: caps, cooldown"]
    R["registry (ctl::registry)"]
    X["backend executors"]
    L["activity log (agent_activity)"]
    SG["spawn guard: cap, disk, rate"]
    W["worktree gate + auto-approval"]
  end
  subgraph App["Tauri app"]
    B["CtlBridge (pending map, ready_boot)"]
    CH["ConfigHandle: update lock + notifier"]
    CF["config:changed {rev, config}"]
  end
  subgraph Web["Webview"]
    H["ctl handlers (src/lib/ctl)"]
    C["confirm dialog"]
    J["Jotai atoms"]
    V["Agent activity view + toast"]
  end
  A1 --> U
  A2 --> U
  A3 --> U
  U --> D --> G --> R
  D --- CW
  G -- "destructive and not free mode" --> CG --> B
  CW -. "client closed" .-> CG
  R --> X
  R -- "executor = frontend" --> B
  B -- "ctl:request / ctl:confirm" --> H
  H --> J
  H --> C
  H -- "ctl_respond" --> B
  X --> CH --> CF --> J
  D --> L -- "ctl:activity" --> V
  A3 --> SG --> W
  X --> SG
  W -- "agent control on, guard passes" --> X
```

```mermaid
sequenceDiagram
  participant CLI as nergal ctl
  participant D as daemon
  participant Cfg as config.json
  participant F as webview
  participant DB as agent_activity
  CLI->>D: initialize {_nergal_session_hint}
  CLI->>D: nergal/ctl {command, args}
  D->>D: resolve caller (session | external label)
  D->>D: lookup + validate args
  D->>Cfg: read agent_control
  alt agent control off and command not allowed
    D->>DB: insert refused
    D-->>CLI: {ok:false, reason: agent_control_disabled}
  else destructive and needs a dialog
    D->>D: ConfirmGate admit (caps, cooldown)
    D->>F: ctl:confirm {id, caller, command, args, why}
    alt user answers
      F-->>D: ctl_respond {id, allow | deny}
    else 90 s pass
      D->>F: ctl:confirm-cancel {id}
    else CLI closes the connection
      D->>F: ctl:confirm-cancel {id}
      D->>DB: insert cancelled
    else webview reloads
      D->>D: reset() drains the wait as frontend_unavailable
    end
  end
  alt executor = backend
    D->>D: run executor
  else executor = frontend
    D->>F: ctl:request {id, command, args}
    F-->>D: ctl_respond {id, ok, result | error}
  end
  D->>DB: insert entry
  D->>F: ctl:activity {entry}
  D-->>CLI: {ok, result | error}
```

```mermaid
stateDiagram-v2
  [*] --> Lookup
  Lookup --> Refused: unknown_command (also non-public) / invalid_args
  Lookup --> SwitchCheck
  SwitchCheck --> Refused: off and not help/status/set
  SwitchCheck --> Precheck
  Precheck --> Refused: webview not ready / spawn limits
  Precheck --> DestructiveCheck
  DestructiveCheck --> Run: not destructive
  DestructiveCheck --> Run: free mode on and not switch-enabling
  DestructiveCheck --> Admit: free mode off, or switch-enabling
  Admit --> Refused: over a cap / cooldown
  Admit --> Confirm
  Confirm --> Recheck: Allow
  Recheck --> Refused: agent control turned off meanwhile
  Recheck --> Run
  Confirm --> Refused: Deny / 90 s timeout / reload
  Confirm --> Cancelled: client closed
  Run --> Logged
  Refused --> Logged
  Cancelled --> Logged
  Logged --> [*]
```

## Decisions

### D1. One registry in Rust, read by every surface

The registry lives in `src-tauri/src/ctl/registry.rs` as a static list of `CommandSpec { name, summary, args_schema: serde_json::Value, destructive: DestructiveRule, read_only, executor, timeout }`. `DestructiveRule` is `Always`, `Never` or `Depends { when: &'static str, predicate: fn(&Value, &AgentControlConfig) -> bool }`. The predicate sees the stored switch state so that "turns a switch from false to true" is decided against what is on disk (D6). The CLI uses the registry for `help` without the app. The daemon uses it for dispatch. The frontend handler list lives in `src/lib/ctl/frontend-commands.json`; a Rust test asserts that it equals the set of frontend-executor names, and a vitest asserts that every name in it has a handler. This mirrors how the shim vendors `tool_definitions()` from the daemon (single source, `mcp/mod.rs:236`).

- Alternative: registry in TypeScript, backend asks the frontend for it. Rejected: help would need a running webview, and backend executors would be described far from their code.
- Alternative: derive schemas with `schemars`. Rejected: a new crate for ~14 small schemas; hand-written `json!` schemas match the MCP tool definitions style.

Arguments are validated by a small validator in `ctl/schema.rs` that covers the subset the registry uses: `type` (object, string, boolean, integer, number, array), `enum`, `required`, `properties`, `additionalProperties: false`, `minimum`/`maximum`. No external validator crate.

### D2. `nergal ctl` speaks a new JSON-RPC method on the MCP socket; the CLI parses its own tail

The CLI opens the MCP socket, sends `initialize` with `_nergal_session_hint` (the same latching as the shim, `mcp/mod.rs:841`), then `nergal/ctl {command, args}`. Failures travel inside `result` as `{ok:false, error}`, so reason codes survive. `nergal/ctl` is not gated by `mcp_server_enabled`, because agent control is its own switch and must not force MCP registration into agent configs.

`Cli` and `Commands` move out of `main.rs` (private to the binary crate, `main.rs:5-29`, invisible to lib tests) into the lib as `nergal::cli`; `main.rs` keeps only the `match`, so the parsing tests live in the lib and drive the same types the binary uses. The clap variant `Commands::Ctl` captures the whole tail as one raw `argv: Vec<String>` (`num_args(0..)`, `trailing_var_arg`, `allow_hyphen_values`, help and version flags disabled for that subcommand). A pure `parse_ctl_argv(&[String])` then scans the tail once: `--json`, `--timeout <n>` / `--timeout=<n>` and `--args <json>` / `--args=<json>` are accepted at any position, an argument with `=` that does not start with `-` is a pair, the first other argument is the command name (for `help`, the next one is the topic), `--` ends flag parsing, and anything else starting with `--` is a usage error. This was checked against clap 4.5.60: with the first design (`pairs` as a `trailing_var_arg` positional after `command`) clap put `--json` after the first pair into `pairs` (`clap_builder` `arg.rs:544-578` documents that a trailing var arg takes every later token), so `--json` and `--timeout` were lost for the main example; the raw-argv variant keeps every flag.

- Alternative: keep clap flags and set `allow_hyphen_values` on `pairs` only. Rejected: flags would still be swallowed into `pairs` after the first pair, and `help <command>` would need a second positional.
- Alternative: pre-scan `std::env::args` before clap runs, like the `nergal://` short-circuit (`main.rs:62-68`). Rejected: `nergal --help` would not list `ctl`, and the Red tests could not drive it through `Cli::try_parse_from`.
- Alternative: the hook socket. Rejected: fire-and-forget, 250 ms ack, no response body, and control messages skip peer auth.
- Alternative: a third socket. Rejected: duplicates the uid wall, framing and identity for no gain.
- Alternative: expose `ctl` only as an MCP tool. Rejected: external terminals have no MCP client, and the user asked for a CLI.

### D3. Identity: in-Nergal sessions by process, external callers by a labeled ancestor

The existing `ConnIdentity` resolves a session from the peer's ancestors (`mcp/mod.rs:742`, `agents/state.rs:663`). The socket peer of an external call is the `nergal ctl` process itself, so its own executable name (`platform_proc::exe_file_name_of`, `platform_proc.rs:656`) is always `nergal` and says nothing. The label is therefore the first process in the chain peer, parent, grandparent (at most 16, `ancestors_of`, `platform_proc.rs:622`) whose executable is not `nergal`: `external: zsh (pid 4242)`. The recorded peer start time is checked again right before the walk (`start_time_of`, `platform_proc.rs:646`); a mismatch or a chain of only `nergal` processes gives `external (pid N)`. The walk sits behind a `ProcInfo` trait (`ancestors`, `exe_name`, `start_time`) with a `/proc` implementation under `#[cfg(target_os = "linux")]` and a stub under `#[cfg(not(target_os = "linux"))]` that yields `external (pid N)`, so the cross-platform invariant holds and the tests inject a fake chain. `resolve_caller` (`agents/state.rs:663-681`) returns `Unidentified` when the hint does not match the bound session, even though a live PTY shell is an ancestor. Left alone, an agent could export `NERGAL_SESSION_ID=x` and show up as `external: bash (pid N)`, which looks like the user's own terminal in the dialog. So before labeling a caller external, `AgentRuntimeState::ancestor_session(&[u32])` (new, same ancestor scan without the hint check) is consulted; a hit makes the caller kind `session` with the label `unverified: <name>` and the session id as its caller key. Both kinds follow the same rules. The user allowed external terminals; the uid wall (`peer.matches_current_process()`, `mcp/mod.rs:717`) already rejects other users.

- Alternative: label with the peer's own exe. Rejected: always `nergal`, which defeats attribution.
- Alternative: external callers need a token printed in Settings. Rejected for now: any same-uid process can read the token file, so it adds friction, not safety. Revisit if a multi-user host appears.
- Alternative: refuse external callers when agent control is on and free mode is off. Rejected: contradicts the settled decision.

### D4. The switches live in config, backend-owned; one locked write path; an injectable config handle

`agent_control: { enabled: false, free_mode: false }` joins `BACKEND_OWNED_CONFIG_KEYS` (`commands/config_misc.rs:21`). Only `agent_control_set` (UI) and `agent-control.set` (ctl) write it. The daemon reads it with `Config::load_read_only()` on every call (the existing per-frame read at `mcp/mod.rs:853` uses `Config::load()`, which can write a `.corrupt` backup; the ctl arm uses the read-only variant).

Seams, so the safety logic is testable and race-free:
- `Config::load_from` / `load_read_only_from` (private today, `config.rs:504`, `:538`) become `pub(crate)`, and `save_to(&Path)` is added. The path-less `save()` is removed from the public surface.
- `Config::update_at(path, notifier, f)` is the only write path: it takes a process-wide `Mutex<()>`, loads, runs `f(&mut Config) -> Result<T, String>` (every current writer already returns `Result<_, String>`; a failed save is formatted into the same `String`), saves only on `Ok`, bumps the revision and calls the notifier, all inside the lock. `Config::update(f)` is the production form over `config_path()` and the global notifier. `Config::patch_raw(f)` does the same for the raw-text write of `set_notification_level`. All eight current writers move onto it (list in implementation.md).
- A `ConfigHandle { path, notifier }` value (`ConfigHandle::app()` in production) sits in `DaemonContext`. Executors and the side-effect setters take it, so tests pass a temp path and a local notifier and never touch the developer's config or a global.
- The change notifier is an `RwLock<Option<Arc<dyn Fn(&Config, u64) + Send + Sync>>>` set in `lib.rs` (and clearable), not a `OnceLock`. Tests use `update_at` with a local notifier and never register the global one.
- `AgentControlConfig` is passed as a parameter to `create_worktree_session` / `request_session_resume` and to the authorizer, like `cfg: &AgentWorktreesConfig` (`mcp/mod.rs:543`), instead of being read inside them.
- A scan test fails when any source outside `config.rs` calls `.save()` on a config or writes `config.json`. It ignores everything after the first `#[cfg(test)]` line of a file, and exempts two files with a reason: `migrate_legacy.rs` (`rewrite_known_configs`, `migrate_legacy.rs:323`, a one-time rewrite of legacy names at startup, `lib.rs:379`, before the daemon, the UI or any other writer exists) and `atomic_write.rs` (the primitive itself).

- Alternative: an in-memory authoritative copy, so a hand edit of `config.json` does not flip it. Rejected: same-uid code can also edit the DB or the binary; the extra state adds drift risk for no real boundary. Stated in the Security model.
- Alternative: keep them in SQLite. Rejected: config is where every other switch lives, and Settings already binds to the config atom.
- Alternative: a lock only around the agent-facing writers. Rejected: the race that matters is an agent write against a human UI write of the kill switch, so every writer must share the lock.

### D5. Authorization order, the confirmation dialog, and its limits

Order: lookup (a missing or internal name is `unknown_command`) → argument validation → switch check → destructive decision → precheck (webview readiness and spawn limits, for commands that declare one, also when no dialog is needed) → admit → confirm (if needed) → re-check of `agent_control.enabled` after Allow (except `agent-control.set`) → run → log. Destructive calls ask through the bridge (`ctl:confirm`); the frontend shows `confirm()` (`lib/confirm.ts:60`) with `destructive: true` and `enterConfirms: false`, the same anti-stray-Enter rule the deep-link spawn uses. `confirm()` gains an `AbortSignal` option so a queued or active dialog can be dropped.

Timing defaults (reversible, chosen here):
- Dialog timeout 90 s. The agent shell tools are the shortest-lived party: Claude Code's Bash tool times out at 120 s by default, and other agents' limits were not verified here. The CLI default `--timeout` is 100 s so that the CLI answers before a 120 s shell kill, and the help text says to pass `--timeout` below the shell tool's own limit.
- Client gone means call cancelled. `handle_connection` (`mcp/mod.rs:810-862`) awaits `dispatch` inline and reads nothing while it waits, so an EOF is never seen. For `nergal/ctl` the daemon races `ctl::execute` against a one-byte read of the same stream (the CLI never pipelines, so a byte or EOF both mean the client is gone) and fires a cancel token. `execute` selects on that token at the confirm wait: it emits `ctl:confirm-cancel`, logs outcome `cancelled`, and runs nothing. A backend executor or frontend call that already started is not aborted.
- Fail closed. If the webview is not ready when a confirmation is needed, or reloads during the wait (`reset()` drains the pending map, D7), the call returns `frontend_unavailable` and nothing runs.

`ConfirmGate` (in `ctl/confirm_gate.rs`) bounds what a same-uid process can do to the user and to the daemon: one pending switch-enabling confirm (others get `confirmation_pending`); a 60 s cooldown after any switch-enabling dialog that was shown and did not end in Allow, Cancelled included (`confirmation_cooldown`), so `--timeout 1` loops cannot raise a dialog per second; one pending destructive confirm per caller key (the session id, or one shared `external` key); at most 4 pending confirms overall, so confirms hold at most 4 of the 32 connection permits (`mcp/mod.rs:709`). Permits are RAII values released on every exit path, and the clock is injectable for the cooldown test.

- Alternative: switch-enabling calls skip the dialog because the user asked the agent. Rejected: a prompt-injected agent could then grant itself control with no human in the loop; one click keeps the user's decision explicit.
- Alternative: queue confirms and show them one by one. Rejected: it trains reflex clicking, and each queued confirm still pins a connection permit.
- Alternative: keep 120 s for the dialog and rely on close detection only. Rejected as the default: a stale dialog survives longer than most agent shell calls; with 90 s it lines up with a 100 s client.
- Alternative: native OS dialog from Rust (`tauri-plugin-dialog`). Rejected: breaks the app's dialog style and keyboard rules.

### D6. Destructive means: data loss, code execution, or capability escalation

The rule set for the first commands is in the agent-control spec. Settings that name a binary, a shell, a socket or an outside command are code-execution vectors (`claude_binary`, `default_shell`, `hook_socket_path`, `summary.agent_command`, `summary.api_base_url`, `transcripts_directory`). Turning on `mcp_server_enabled`, `cross_session.enabled` or `agent_spawned_worktrees.enabled` widens what agents can do, and so does changing `agent_spawned_worktrees.soft_worktree_cap`, which is the limit this change enforces on agent spawns. `session.close` is not destructive: it is a soft close with Undo (`stores/sessionTabs.ts:106`).

`agent-control.set` is destructive exactly when it turns `enabled` or `free_mode` from `false` to `true` against the stored state; the predicate takes the stored `AgentControlConfig` for that. The decision happens before the dialog, so the write recomputes the false-to-true set inside the `update` closure and returns `invalid_state` unless it is contained in the authorized set (empty without a dialog, the confirmed switches after Allow). Otherwise a user turning agent control off while a dialog is open would see the agent turn it back on. Setting a switch to the value it already has, or turning one off, never asks.

- Alternative: every mutation is destructive. Rejected: the user wants free agent operation for routine actions; a dialog per theme change trains the user to click "Allow" blindly.
- Alternative: the predicate fires on "any key set to true". Rejected: it would ask for a no-op `enabled=true` while on, and the spec and test would disagree with the code.

### D7. Backend→frontend bridge: pending map, one readiness representation, drain on reload

`CtlBridge` (Tauri managed state) holds `pending: Mutex<HashMap<u128, PendingEntry>>` (a call or a confirm, each with a oneshot sender; ids are random 128-bit values, not a counter) and `ready_boot: Mutex<Option<String>>`. There is no separate `ready` flag: `frontend_ready()` is `ready_boot.is_some()`. `call()` returns `frontend_unavailable` when not ready, otherwise inserts a sender, emits `ctl:request` , and awaits with the command's timeout (default 10 s). `ctl_respond` takes the calling `tauri::Webview`, ignores the reply unless its label is `main`, then removes and fires the sender; an unknown id is ignored. The frontend calls `ctl_frontend_ready(boot_id)` once its listeners are attached. `reset()`, called on `main` webview page-load start, clears `ready_boot` and fires every pending sender with `Unavailable`, so waiting calls and confirms end at once instead of at their timeouts. A session whose activation call failed is tried at most 2 times (5 s each, 1 s apart) while the webview stays ready (a `frontend_timeout` or `frontend_error` does not need a reload to recover); after that, or on a reload, it waits in a deferred-activation queue. The queue is in memory (decision, reversible): the session's first prompt is memory-only too (`PtyManager.pending_prompts`), so a DB flag for "first turn pending" would restore the fresh spawn but not the prompt, and a restart already degrades to a normal session that continues. Alternative: a persisted flag. Rejected for that reason and because it adds a migration. The queue is replayed on `ctl_frontend_ready` and also after every answered non-replay `frontend_call` (the webview is demonstrably alive), with no timer. A replay checks readiness before it takes anything, drops an entry whose session no longer exists in the DB, tags its own calls `origin: Replay` (their replies never start another replay, so it cannot loop), and re-queues an entry on any failure. `session.open` of an id held in the queue checks readiness first, then takes the entry out, re-queues it if the call fails, and activates it as `create` (fresh), so the agent's natural recovery after `opened: false` starts the first turn instead of resuming in continue mode. A user click in the sidebar before any replay is the accepted residual: the session only appears in the sidebar after a `get_workspaces` refresh, and the next answered call or `session.open` replays it. The webview calls `ctl_frontend_ready` only after its listeners are attached AND the sidebar has loaded the workspaces and restored the layout (`workspacesAtom` starts as `[]`, `stores/workspace.ts:90`, and `addSessionToWorkspace`, `stores/sessionActivation.ts:10-17`, does nothing on an empty list; the layout restore would also overwrite the active session). `ctl_frontend_ready` is an `async` Tauri command that stores the boot id and returns at once; the replay of the drained queue runs in a spawned task, so the command never waits on `frontend_call`. The daemon reaches the bridge through `DaemonContext.host: Arc<dyn CtlHost>`, the same pattern as `delivery: Arc<dyn SessionDelivery>` (`mcp/mod.rs:85`). The `CtlHost` trait is defined once in implementation.md §4 and every caller uses only those methods.

Read commands never need the bridge to answer: `session.list` fills `is_open` from `session.tabs` when the webview is ready and reports `null` otherwise.

- Alternative: frontend-only commands as plain events with no answer. Rejected: the agent could not know whether `session.open` worked.
- Alternative: move UI state into Rust. Rejected: panes, tabs and views are frontend state by design (`docs/architecture.md`, Communication patterns 3); moving them is a rewrite with no user value.
- Alternative: leave waiting calls to time out on reload. Rejected: a dialog that no longer exists would pin a permit for 90 s.

### D8. `config:changed` carries a revision; the frontend attaches first and merges by key

The notifier of D4 emits `config:changed {rev, config}`. `rev` comes from a process-wide counter bumped inside the write lock, so event order equals write order. A new command `get_config_snapshot` returns `{rev, config}` read under the same lock. In `App.tsx` the listener is attached before the snapshot is requested. `configRevAtom` is `number | null`: `null` means nothing was applied yet and the first event or snapshot always applies, because a process that has not written yet reports `rev` 0 and a strict "greater than 0" rule would drop the initial config. After that the frontend ignores any event or snapshot whose `rev` is not greater than the last applied one. The frontend keeps `configBaselineAtom`. `mergeConfigChange(current, baseline, disk)` is a pure helper: keys that changed on disk overwrite the atom, other keys keep it. `save_config` callers send `changedConfigKeys(current, baseline)` only; Settings Save and the keymap migration in `App.tsx` stop sending the whole config.

- Alternative: replace the atom on every event. Rejected: the Settings form edits the same atom before Save (`SettingsPanel.tsx:3346`), so unsaved edits would vanish.
- Alternative: a file watcher on `config.json`. Rejected for now: it would also catch hand edits, but echoes every own write and adds a watcher; every in-app writer already goes through the locked write path.
- Alternative: keep the plain `get_config` and compare payloads. Rejected: two writes in flight can arrive reversed, and a late `get_config` can overwrite a newer event; only a revision orders them.

### D9. `settings.set` writes only an explicit allowlist of leaf keys

`ctl/commands/settable.rs` holds a typed table of settable leaf paths, each with `{path, kind (bool | string | int | enum | string-or-null | string-list), destructive, route (plain | side-effect(name))}`. A path not in the table is refused: `not_settable` when it exists in the serialized default config (this covers every object key such as `agent_control`, `summary`, `cross_session`, `agent_spawned_worktrees`, and every descendant of an object), `unknown_setting` otherwise. The first review of this plan treated maps and arrays as leaves and matched destructive keys by exact name; that let `settings.set key=agent_control value={...}` write both switches with no dialog, and the same trick reached `summary.agent_command`. With an allowlist an ancestor key can never match, so the destructive and redirect rules cannot be bypassed by writing the parent object. A test walks the leaves of `Config::default()` and fails when a leaf is neither in the table nor in an explicit `NOT_SETTABLE` list with a reason, so a new config field is not settable by default.

Keys with side effects call the same core the Tauri command uses: `mcp_server_enabled` → `mcp_set_enabled`, `cross_session.enabled` → `cross_session_set_enabled`, `agent_spawned_worktrees.enabled` → `agent_worktrees_set_enabled`, `notification_level` → `set_notification_level`, `scratchpad_path` → the scratchpad path core. Each becomes a `*_with(&ConfigHandle, ..)` function with the Tauri command as a thin wrapper, so the executor can be tested against a temp config. Theme keys go to `theme.set`, because the theme registry is frontend-owned (`lib/themes.ts:95`, `normalizeThemeId` at `:365`) and an unknown id silently collapses to the default there. The activity log redacts a `settings.set` value by the name of the target setting (D12).

- Alternative: derive settable keys by flattening the serialized config. Rejected: JSON cannot tell a struct from a map, so object-valued keys become writable by accident.
- Alternative: `settings.set theme_mode` validates through the bridge. Rejected: two commands for one action; `theme.set` is clearer in help.

### D10. `session.create-worktree` builds directly; the MCP tool auto-approves asynchronously; both are bounded

The ctl command is synchronous for the caller. The generic `execute` pipeline is the only place that confirms, so the executor never raises a second dialog. Order: validate → `execute`'s admit and confirm → executor. Because a dialog can last 90 s, the executor does not hold a limit ticket across it: a `check` (no ticket) of webview readiness and the spawn limits runs in `execute`'s pre-confirm step for this command, so a call that cannot succeed never asks (`frontend_unavailable`, `worktree_limit`, `rate_limited`); after Allow, `execute` itself re-reads `agent_control.enabled` for every command except `agent-control.set` (`agent_control_disabled` when it was turned off while the dialog was open, mirroring the "true halt" re-check of `approve_worktree_request`, `worktree_sessions.rs:775-778`; this also covers a destructive `settings.set`), then the executor acquires the spawn ticket (re-checking the limits) and runs `host.build_worktree` (`build_worktree_session`, `mcp/worktree_sessions.rs:922`, becomes `pub(crate)`, on `spawn_blocking`) → `queue_session_prompt_inner` → async `frontend_call("session.activate-new")` with at most 2 attempts → return the session. It does not touch the gate queue, because no human decision is pending. If every activation attempt fails after the build, the session stays in the DB, a deferred activation is queued (replayed as D7 says), and the command returns `ok` with `opened: false, activation: "deferred"`, not an error: an error would invite a retry and a duplicate worktree. The worst case (dialog 90 s, then build, then 2 x 5 s) can still pass the 100 s client timeout, so help says a `client_timeout` after Allow may have created the session and the caller should `session.list` before retrying.

Blocking work in the daemon: the worktree count is `git worktree list`, a subprocess. `CtlHost::worktree_count(repo)` is `async` and runs it on `spawn_blocking`; the ctl pre-check and the post-Allow `try_acquire` both call it. The two MCP tool arms use a new `run_blocking_effect` wrapper instead of `run_blocking_tool` (`mcp/mod.rs:176-191`), because that one abandons the closure after `TRACKER_TOOL_TIMEOUT` (20 s) and maps the result to a tracker error, while these tools insert a request or start an auto-approval as a side effect: an abandoned call would leave an orphan request the agent never hears of. The new wrapper has no timeout, awaits the join handle, and returns the tool's own `Value`.

The default agent is resolved inside the build: the approval deps carry `resolve_agent: Arc<dyn Fn(&Path) -> AgentId>` (built from `agent_overrides` and `default_agent`), which the build calls with the repo path, because the per-project override (`Config::resolve_agent_for_project`, `config.rs:583-589`) needs the repo path, known only inside `build_worktree_session`. Manual and automatic approval therefore both keep honoring overrides.

The MCP tool `create_worktree_session` keeps its contract: it returns `pending` at once. Auto-approval is decided at creation time (`auto = agent_control.enabled && (free_mode || no escalation input) && host.frontend_ready() && guard passes`). When `auto`, the request goes into a separate `auto_inflight` map of the gate, never into `pending`: the gate UI does not list it, the timeout sweep does not see it, `cancel` leaves it, and `status` reports `pending` until it resolves. A spawned task calls `host.spawn_auto_approve(id, ticket)`, which is a spawn of the pure `run_auto_approve` (testable with `FakeHost`); it shares `activate_with_retry` with the ctl path. The `SpawnTicket` is moved into the call, so the in-flight slot (per caller and per workspace) is held until the build ends, not until the tool returns. The task first re-evaluates `enabled && (free_mode || !escalation_inputs(req))` and, when it no longer holds, resolves the request `failed` ("agent control disabled before build", or "auto-approval conditions changed before build" when only free mode went off) without building; then it runs `approve_worktree_core` on `spawn_blocking`, then awaits `frontend_call("session.activate-new")` outside the blocking closure with the bounded retry. The MCP arm for these two tools now runs through the new `run_blocking_effect` (not `run_blocking_tool`, `mcp/mod.rs:176-191`, which abandons work at 20 s), because the guard's worktree count shells out to `git worktree list` (`worktree_sessions.rs:683-686`) and must not block a daemon worker; an error reading the count is treated as "send to the human gate", not as zero. When not `auto` the request takes today's path into `pending` and the human gate. `approve_worktree_request` (`mcp/worktree_sessions.rs:751`) becomes a thin wrapper over `approve_worktree_core`. The frontend activation code moves from `approveWorktreeRequest` (`stores/worktreeGate.ts:64`) into `activateApprovedSession`, shared by the manual and automatic paths.

Spawn guard (`ctl/spawn_guard.rs`, pure over injected counts and a clock), reversible defaults: worktree cap = `agent_spawned_worktrees.soft_worktree_cap` when above 0, else 8 (today's default 0 means "no cap", which is too open for agents; `worktree_count` and `free_disk_bytes` already exist, `worktree_sessions.rs:683`); free disk at least 2 GiB; at most 6 create or resume requests per caller key in 60 s (resume counts too, matching the spec; it has no cap or disk check since it makes no worktree) and at most 2 builds in flight per caller key; in-flight builds also count towards the workspace's cap. A failed guard sends the MCP path to the human gate and refuses the ctl path with `worktree_limit` or `rate_limited`. Session ids and slugs share one unique stamp: `{ws6}-{ts}-{n}` and `{slug}-{ts}-{n}` with one process-wide counter value `n` per build, because `{ws6}-{ts}` with a seconds timestamp (`worktree_sessions.rs:1002-1005`) collides on the primary key when two sessions are created in one second, and the slug (`derive_worktree_slug`, `commands/workspaces_sessions.rs:35-47`, with the fallback name `agent worktree` at `worktree_sessions.rs:937-942`) collides on the worktree directory when two creates carry no, or the same, `branch_name`; the other creators (`commands/branches.rs:279`, `workspaces_sessions.rs:494`) keep their format, and no code parses the id.

- Alternative: the frontend auto-approves on `worktree:request`. Rejected: the policy decision would live in the webview, and a reload while a request is pending would miss it.
- Alternative: the MCP tool approves synchronously and returns `approved`. Rejected: changes a specified contract and can exceed the agent's tool-call timeout during `git worktree add`.
- Alternative: re-check `agent_spawned_worktrees.enabled` for the ctl path. Rejected: agent control is the broader switch; requiring both confuses the user.
- Alternative: insert the auto request into `pending` and take it immediately. Rejected: a gate refetch in that window shows a request the user can Deny, and the spec says the gate never lists it.
- Alternative: ask the user when a limit is hit on the ctl path. Rejected for now: refusing is simpler and fail-closed, and raising the cap is itself a destructive setting.

### D11. A session must be shown in a pane to start

The PTY spawns when the terminal shows the session in a pane (`components/terminal/terminalService.ts:496`, `showInPane` → `start_claude_session`). So `session.create-worktree` and `session.open` always place the session, `focused` by default, `side` on request, through `addAndPlaceSessionAction` (`stores/sessionPlacement.ts:24`). An agent that creates a session therefore moves the user's focus unless it asks for `side`.

- Alternative: spawn headless and attach later. Rejected: needs a PTY size before the pane exists; a separate change if users ask for it.

### D12. Activity log in SQLite, toasts in the frontend

Migration `037_agent_activity.sql` adds the table and index from the spec. `ctl/activity.rs` inserts under the brief DB lock (`DaemonContext::with_db`, `mcp/mod.rs:99`), prunes to 5000 rows in the same statement batch, and emits `ctl:activity`. Redaction (`ctl/redact.rs`) takes the command name: it masks arguments whose name looks like a secret (matched by name segments split on `_`, `.`, `-`, so `api_key` matches and `keyboard_ownership`/`keymap_overrides` do not), keeps the `key` argument of `settings.get`/`settings.set` because it names a setting, and for `settings.set` masks `value` when the target setting name looks like a secret. The `ctl:activity` payload adds `read_only` from the registry (false for the synthetic `worktree.auto-approve`), because the frontend has no registry and the table needs no such column. The frontend listener appends to `agentActivityAtom`, raises the toast for non-read-only executed calls, and rate-limits refused-call toasts per caller label (30 s). The view is a singleton tool view `agentactivity` in the right panel, following `crosssession` (`stores/rightPanel.ts:11`, `components/layout/RightPanel.tsx:445`) and the virtual-tab rule (`docs/patterns.md` §11; panel-categories spec: category `tool`). The palette gets a key-less "Open Agent Activity" entry (`keys: ""` exists already, `stores/shortcuts.ts:943`), so no keybinding is added and `docs/shortcuts.md` does not change.

- Alternative: log to a JSONL file. Rejected: the view needs paging and the DB already has a migration runner.
- Alternative: the backend sends toasts. Rejected: toasts are a frontend atom (`stores/toast.ts:18`).
- Alternative: redact only by argument name. Rejected: `settings.set value=...` for a secret-looking setting would reach the log in clear.

### D13. Coverage ledger keeps "absolutely everything" honest

`src-tauri/src/ctl/coverage.rs` holds the ledger as a static table. A Rust test reads the invoke handler list from `lib.rs` with `include_str!` and the shortcut ids from `src/stores/shortcuts.ts` with `include_str!`. The handler block is tokenized by splitting on commas and whitespace and keeping the last `::` segment of each token that is an identifier, so the last entry (which has no trailing comma, and which the earlier `([a-z_0-9]+),` regex would have dropped) is read. The test checks each name appears exactly once. `pending` entries carry the sub-issue id. Sub-issue 4 ends with an empty `pending` list.

- Alternative: a manual checklist in the issue. Rejected: drifts the first time someone adds a command.

## Security model

**Threat model.** Single user, single machine. Callers are processes of the same uid: agents inside Nergal PTYs, the user's own terminals, and anything else the user runs. The uid wall on the socket is the only hard boundary, as the nergal-mcp-server spec already states.

**With agent control off (default):** a caller can run `help`, `agent-control.status`, and `agent-control.set` that turns the switch on only after the user clicks "Allow". Every other command is refused and logged. The existing MCP tools keep their own gates; worktree requests wait in the human gate. Switch-enabling dialogs are limited to one at a time with a 60 s cooldown after a Deny, so a loop of `agent-control.set` calls cannot flood the user.

**With agent control on, free mode off:** non-destructive commands run at once, each logged and toasted. Destructive commands (data loss, code-execution settings, capability-widening switches, escalation inputs on worktree sessions) wait for the user's click. Worktree requests without escalation inputs are approved automatically, within the worktree cap, free-disk check and per-caller rate limit.

**With free mode on:** everything runs without a dialog, except turning a switch on. Every action is still logged and toasted. The spawn limits still apply.

**What the switches are not.** A same-uid agent with a shell can edit `config.json`, the SQLite DB or the binary directly, and bypass every switch. The switches, the dialog and the log protect against agents that act through Nergal (accident, prompt injection, an agent whose own sandbox allows the socket but not the file), and make every action visible. They do not sandbox a hostile process of the same user.

**Prompt injection.** An agent may read hostile text: a web page, an issue body, a relayed cross-session message. That text may tell it to run `nergal ctl`. Mitigations: off by default; turning it on needs one click; code-execution settings and escalation inputs need a click unless the user chose free mode; settings are reachable only through an explicit allowlist, so writing a parent object cannot slip past a rule; every action is logged with its caller and toasted with a "View" link; cross-session messages stay labeled advisory (cross-session-messaging spec). The dialog shows the caller label, so the user can see which session or terminal asks. Auto-spawned sessions can call `ctl` too, so the per-caller rate limit and the worktree cap bound recursive fan-out.

**Sandboxed agents.** An agent sandbox that blocks writes outside the workspace (Codex workspace-write) may still reach the socket. Without the destructive rule, such an agent could escape its sandbox by setting `claude_binary`. The destructive rule keeps that behind a click unless free mode is on. Free mode copy in Settings states this.

**Dialog spoofing.** The dialog runs in the webview, answered only through the Tauri command `ctl_respond`. Agents cannot invoke Tauri commands. As defense in depth against the child webviews of `browser-child-webview` (pages of arbitrary content in the same process): the protection is the capability (only the `main` window has the command permissions; child webviews get none) plus the label check in `ctl_respond`, which rejects any webview whose label is not `main`; request ids are random 128-bit values, so a reply cannot be forged by counting. `emit_to("main")` is not part of the protection: a JS `listen()` registers with target `Any` and still receives it. Enter alone does nothing, Escape denies, and Ctrl+Enter allows once "Allow" is enabled (Revisions 1 and 2). A dialog the user never sees (webview not ready, reload) fails closed.

**Lost updates on the kill switch.** All config writers share one lock, so an agent write that loaded `enabled: true` cannot save over a user's later "off".

**Redaction.** The log never stores values of arguments that look like secrets, nor the value of a secret-looking setting set through `settings.set`, and cuts long strings. Prompts are cut to 80 characters in the log; the full prompt only reaches the target session.

## Risks / Trade-offs

- [The frontend handler for a command throws or hangs] → 10 s timeout returns `frontend_timeout`; the handler wrapper catches exceptions and answers `frontend_error` with the message.
- [An agent floods toasts] → read-only commands do not toast; refused calls are rate-limited; mutating calls toast once each. A grouped toast is a follow-up if real use shows noise.
- [The webview reloads while a call waits] → `reset()` ends every waiting call and confirm as `frontend_unavailable`; a build whose activation failed is activated on the next ready.
- [A killed `nergal ctl` leaves a dialog open] → the close watch cancels the confirm and closes the dialog; a 90 s timeout backs it up.
- [The close watch misreads a stray byte as a close] → the CLI never pipelines; a pipelined request is a protocol violation and ends the call as cancelled.
- [The 8-worktree default cap or the 6-per-minute rate limit blocks a legitimate fan-out] → both are constants documented here and the cap follows `soft_worktree_cap`; raising it is a destructive setting. The MCP path falls back to the human gate instead of failing.
- [Coverage ledger parsing breaks when `lib.rs` formatting changes] → the test fails loudly with the parse error; it targets the `generate_handler![` block only and asserts at least 250 names.
- [Changed-keys saves miss a key that the Settings form edits outside the config atom] → those fields (OpenSpec dir, plans dir, Obsidian) already save through their own commands (`SettingsPanel.tsx:3358`); unchanged.
- [Auto-approval moves the user's focus] → `placement` defaults to `focused` to match manual approval; `session.create-worktree` accepts `side`.
- [Migration number clash with another in-flight change] → `037` is the next free number on this branch; renumber at implementation time if another change lands first.
- [`approve_worktree_core` refactor regresses manual approval] → the existing gate tests run unchanged against the wrapper; new tests cover the auto path.
- [Moving every writer onto `Config::update` changes error handling at call sites] → `update` returns the closure's own `Result`, so each Tauri command keeps its error type; the scan test proves none was missed.
- [A Ctrl+Enter meant for the terminal (fullscreen toggle, Claude Code send-now through `leader .`) lands on a dialog that just stole focus] → Ctrl+Enter acts only once the 700 ms "Allow" lock has passed, the same window that stops a click already on its way; past that window the dialog has been visible long enough to be read.

## Migration Plan

- The config gains `agent_control` with serde defaults; old configs load with both switches off.
- Migration `037_agent_activity.sql` creates the table; no backfill.
- Rollback of the feature: turn agent control off. The new table and the activity event have no other consumer. A downgrade leaves an unused `agent_control` key and an unused table.
- Changes that apply even with agent control off, and so are not undone by the switch: the eight config writers on the shared lock; `save_config` with changed keys only and the snapshot-based config load in `App.tsx`; the new session id, slug and branch format `nergal/{slug}-{ts}-{n}` for every agent-created worktree; the two MCP tool arms on `run_blocking_effect`; `Cli`/`Commands` in the lib. Mitigation: the existing gate, config and CLI tests run unchanged against them, and a full revert of the change's commit restores the old behavior (no data migration depends on them; the only schema change is the additive table).

## Revision 1: Ctrl+Enter allows a confirmation raised by external input

**What changed.** The walk of 2026-12-20 found that the "Allow agent action?" dialog had no keyboard path to Allow: Enter denies, so the user had to reach for the mouse on every destructive call. The user decided: Ctrl+Enter allows, Enter alone keeps denying, and the 700 ms lock still applies. The rule covers every confirmation that opts out of Enter (`enterConfirms: false`): the agent-action dialog, the deep-link gate and the free-mode switch in Settings, so the three behave the same.

**Decision.** `ConfirmHost` resolves Enter through one pure function that takes the options, the Ctrl state and the lock state and returns confirm, cancel or nothing. For `enterConfirms: false`: Enter cancels, Ctrl+Enter confirms when the lock has passed and does nothing while locked. Other confirmations keep Enter confirms, and Ctrl+Enter there confirms too (the same action, no new path). Every keyboard confirm, on any confirmation, waits for the lock: today Enter on an ordinary confirmation ignores `confirmDelayMs`, which only the agent-action dialog sets, so no current caller changes. The proceed button shows the `ctrl+enter` chip, the pattern of the text-field modals (`docs/patterns.md` §5.3); the Cancel button keeps its `esc` and `enter` chips.

**Alternatives considered.**
- Keep mouse-only Allow: safest against a stray key, but the user rejected it in the walk; the lock already guards the race the rule was written for.
- Enter allows after the lock: Enter is the key a user typing in the terminal presses most, so a dialog that steals focus would turn a stray Enter into an Allow; the deep-link spec forbids it.
- A different chord (Alt+A): no precedent in the app; Ctrl+Enter is the documented confirm chord of the content-heavy modals.

**Why the lock gates Ctrl+Enter.** A chord pressed while the dialog is appearing was meant for the terminal (Ctrl+Enter toggles the fullscreen terminal). The same 700 ms that stop a click on its way stop that chord; a locked Ctrl+Enter is swallowed, not forwarded, so it neither allows nor toggles fullscreen behind the dialog.

## Revision 2: Enter does nothing on a confirmation raised by external input

**What changed.** In the re-check of 2026-12-20 the user ruled that Enter must not deny: Escape is the deny key, and denying on Enter is counterintuitive. Revision 1 kept "Enter cancels" from the deep-link gate (confirm-deep-link-session-spawn D5). The agent-control scenario "Ctrl+Enter allows and Enter alone does not" already required the dialog to stay open after Enter, so the code that cancelled on Enter did not match it.

**Decision.** For `enterConfirms: false`, plain Enter does nothing: the key event is still swallowed, so a focused footer button cannot activate natively and the key does not reach the terminal behind the dialog. Escape denies (the dialog's existing close path), Ctrl+Enter allows after the lock. The Cancel button drops its `enter` chip and keeps `esc`. Confirmations with `enterConfirms` left on keep Enter confirms.

**Alternatives considered.**
- Keep Enter cancels (Revision 1): a stray Enter then denies a call the user wanted, and a deny starts the 30 s cooldown; the user rejected it.
- Let Enter pass through to the focused button: Base UI focuses a footer button, so Enter would click it, whichever it is; that is the native activation the capture handler exists to stop.

## Revision 3: Agent activity keys, top bar button and the confirmation body ring

**What changed.** The walk of 2026-12-21 asked for four things in the Agent activity view and one in the confirmation dialog. The view had no shortcut (palette only), no way to copy a row, no page keys and no top bar button. The confirmation body, made focusable in the frontend review round, took the initial focus and showed the project ring, which is the theme foreground (white on dark themes), not the theme accent.

**Decisions.**
- `leader Shift+A` opens the view. Leader is the home of new bindings (`docs/shortcuts.md`), `leader a` is the Activity drawer, and the Shift variant pairs them the way `leader Shift+F` sits next to `leader f`. No current binding uses it.
- The top bar button shows only while agent control is on, like the Cross-session button follows its switch. With control off the log only gains refused rows, and Settings keeps its "Open agent activity" button.
- A row copies as one line with the full date, so a pasted row is unambiguous on any day: `YYYY-MM-DD HH:MM:SS · caller · command · args · result`, args left out when empty. The copy goes through `terminal_clipboard_write`, the Wayland-safe writer the notification history uses.
- PageUp and PageDown move 10 rows, a fixed step that does not depend on the panel height, so the test states exact indexes.
- The dialog takes its initial focus on the dialog content through Base UI `initialFocus`. Base UI focuses the first tabbable element on open, which is now the body; the post-open `requestAnimationFrame` focus lost that race. The body ring uses the theme ring token and shows on keyboard focus only.

**Alternatives considered.**
- `leader y` or another free letter: no mnemonic, and the pair with `leader a` is easier to remember.
- Always show the top bar button: it adds a button for every user who never turns agent control on.
- Remove `tabIndex` from the body: a long prompt could then be scrolled only with the mouse, the gap the frontend review closed.

## Revision 4: The confirmation takes the keyboard from a browser page, and the body ring shows after Tab

**What changed.** The walk re-check of 2026-12-21 found two gaps. A dialog that opens while a browser page has keyboard focus leaves the keys in the page (Escape and Ctrl+Enter reach the page). And after Tab the body showed no ring: Base UI's focus trap moves focus with `.focus()`, and WebKitGTK does not match `:focus-visible` for programmatic focus, the reason keyboard-navigation rings in this project use `:focus` (the chips in `BranchesChip.tsx`).

**Decisions.**
- `ConfirmHost` asks the browser panel to hold the page focus when the first dialog of the queue opens and gives it back when the queue empties. The mechanism lives in the browser change (`browser-child-webview` design Revision 5); this change owns the dialog behaviour.
- The body ring uses `:focus` with an inset ring in the theme ring token. Initial focus is on the dialog content, so the ring shows only once the body takes focus (Tab, or a click inside the body).

**Alternatives considered.**
- Keep `:focus-visible` and add a keyboard-modality flag: more state for one element, and the project already settled on `:focus` + `ring-inset` for keyboard navigation in WebKitGTK.

## Revision 5: Tab reaches the confirmation body

**What changed.** The re-check of Revision 4 on the installed app still showed no ring after Tab. The `:focus-visible` diagnosis of Revision 4 was not the cause: the global capture-phase Tab router in `useKeyboardShortcuts.ts` consumes Tab everywhere except the terminal, quake, text inputs and the worktree gate, so Tab never moved focus inside the dialog. The same re-check found that a copied Agent activity row with no args shows `{}`: the ctl log stores the scrubbed args object as JSON, and an empty object is `{}`, not an empty string.

**Decisions.**
- The Tab routing decision moves into a pure helper, and a target inside an element marked for native Tab gets the browser's own Tab. `ConfirmHost` marks its dialog content. The worktree gate keeps its own exemption.
- The footer buttons leave the Tab order (`tabIndex={-1}`), so Tab and Shift+Tab move between the dialog content and the body only. The dialog's keys stay Escape and Ctrl+Enter (or Enter where it confirms), as the footer comment already states; a Tab-reachable Allow button would let Space allow a call outside the key path that `confirmKeyAction` guards.
- An args summary of `{}` or `[]` counts as no args in the row and in the copied line. The frontend reads it, so rows already in the log show right too.

**Alternatives considered.**
- Exempt any `role="dialog"` from the router: every other dialog would change its Tab behaviour in the same change, without a walk of each.
- Store an empty string in Rust for empty args: rows already in the log would keep `{}`, and the frontend would still need the check.

## Revision 6: The confirmation shows over the fullscreen terminal

**What changed.** The close checks of 2026-12-21 found that a confirmation raised while the terminal fills the window stays invisible: the fullscreen terminal layer sits at `z-[60]` and every dialog of `ui/dialog.tsx` (the confirmation, Settings, the palette) at `z-50`, so the call waits unseen until it times out. Leaving fullscreen showed the dialog at once.

**Decisions.**
- The fullscreen terminal layer moves to `z-[48]`: above the quake overlay (`z-[45]`, `QuakeTerminal.tsx`), Zen and the browser host (`z-40`), and below the dialog layer (`z-50`). Every modal of the app then shows over the fullscreen terminal, the Settings panel and the palette included, which had the same gap before this batch. The worktree gate and the which-key popover (`z-[60]`) keep showing over it.
- The class lives in a small module next to `Workspace.tsx`, so a test can compare its layer with the dialog layer read from `ui/dialog.tsx`.

**Alternatives considered.**
- Raise the dialog layer above `z-[60]`: the select and menu positioners (`z-[60]`, `ui/select.tsx`, `ui/dropdown-menu.tsx`) open inside dialogs and would fall behind them.
- Leave fullscreen when a confirmation opens: the user loses the layout for a dialog they may deny, and the other modals keep the gap.

## Open Questions

- Confirm with the user that turning a switch on through `ctl` always asks for one click (D5). The settled decision allows an agent to turn agent control on "when the user explicitly asks"; this design keeps a confirmation on top. Reversible. (Settled by the user on 2026-12-12: always one click; kept as is.)
- Confirm the reversible limits of D5 and D10 (dialog 90 s, client 100 s, cooldown 60 s, cap 8, disk 2 GiB, 6 spawns per 60 s). All are constants in one place.
