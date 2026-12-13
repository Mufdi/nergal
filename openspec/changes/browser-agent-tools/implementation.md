# Implementation Plan: browser-agent-tools

> Grounded in the branch `mufdidev/fri-678-terminal-capabilities`, symbols verified 2026-12-13 against today's tree and against the crate sources in the cargo registry (webkit2gtk 2.0.2, wry 0.55.1, tauri 2.11.1, tauri-runtime-wry 2.11.1, versions from `src-tauri/Cargo.lock`). This change builds AFTER `browser-child-webview` (phase 1) and after `agent-control-foundation` (FRI-687). Phase 1 is not in the tree yet (no `browser_webview/` directory) and is being revised; FRI-687 is in the tree as stubs (`unimplemented!`). Symbols of both are cited from their plans or stubs and marked "(planned)": re-verify them against the merged code before the first task. Behaviour of eval, callbacks and layout comes from the 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1). No code is written here.

## Verified codebase facts (do not re-assume)

Today's tree: MCP daemon
- `src-tauri/src/mcp/mod.rs:85-93` `DaemonContext { db, agents, delivery: Arc<dyn SessionDelivery>, worktree_gate, ctl: crate::ctl::CtlRuntime }`, `Clone`. Built in production at `src-tauri/src/lib.rs:955` and in tests at `mcp/mod.rs:984-987` (`test_ctx`).
- `mcp/mod.rs:203-210` `tool_ok(id, value)` wraps a tool's JSON in `{"content":[{"type":"text","text":value.to_string()}],"isError":false}`. There is no image content item today, so `browser_screenshot` needs a sibling helper that appends `{"type":"image","data","mimeType"}` to `content`.
- `mcp/mod.rs:287` `tool_definitions() -> Vec<Value>` returns 15 entries in a fixed order, each with `name`, `description`, `inputSchema`, `annotations`. `mcp/shim.rs:160-162` builds the degraded `tools/list` from the same function and `shim.rs:231` asserts equality, so a new tool needs no shim edit.
- `mcp/mod.rs:472` `dispatch_with_caller`, `:482` `dispatch(ctx, identity, enabled, req)`; `:491` `tools/call` returns `MCP_DISABLED` (`:44`) when `!enabled`, then matches `name` (`:509` `Some("whoami")` onward). `UNIDENTIFIED_MESSAGE` is at `:804`; tools that need a caller return `err(.., INVALID_PARAMS, UNIDENTIFIED_MESSAGE, None)` when `identity` is `None`.
- `mcp/mod.rs:807` `ConnIdentity`; `handle_connection` at `:885` resolves `identity` on every frame.
- `mcp/mod.rs:1014` test `tools_list_returns_directory_and_messaging_tools` asserts the exact 15-name list and `tools == tool_definitions()`.
- `mcp/annotations_tests.rs:7-26` holds three arrays (`READ_ONLY_LOCAL` of 8, `READ_ONLY_OPEN_WORLD` of 2, `STATE_CHANGING` of 5) that must equal the spec table one to one. `:48-53` `codex_auto_needs_approval` mirrors Codex 0.171's `auto` rule (missing hint = worst case).
- `mcp/delivery.rs:39` `trait SessionDelivery: Send + Sync` is the pattern for a test seam over the live app.
- `mcp/transport.rs:22` `MAX_FRAME_BYTES` is 16 MiB; a screenshot of at most 1568 pixels fits with room.

Today's tree: browser and app
- `src-tauri/src/browser.rs:31` `RESERVED_SHORTCUTS`; `:64` `validate_url` (allows `http`, `https`, `about:blank`); `:102` `browser_register_shortcuts` registers every reserved chord with `unregister` first; `:129` `browser_unregister_shortcuts`. The stop chord needs its own register and unregister pair, because these two handle the whole static set.
- `src-tauri/src/lib.rs:523` opens `generate_handler!`; `:805-811` is the `// Live preview browser` block; `:853-854` `window.with_webview(|pw| ...)` with `use webkit2gtk::WebViewExt` under `cfg(target_os = "linux")` is the in-repo pattern for reaching the `webkit2gtk::WebView`.
- `src-tauri/Cargo.toml:15` has `image = "0.24"` (default features: PNG and JPEG encoders). `Cargo.toml:122-124` is the Linux-only table with `webkit2gtk = "=2.0.2"`. `cairo-rs` 0.18.5 is in the lock (via gtk) with only the `use_glib` feature on; the `png` feature is off, so PNG is encoded with the `image` crate from the `ImageSurface` pixels and `cairo-rs = "0.18"` is added as a direct Linux-only dependency to name the type.
- `src-tauri/capabilities/default.json:4` is `"windows": ["main"]` today; phase 1 changes it to `"webviews": ["main"]`.
- `src/stores/sessionScope.ts:22` `onSessionPruned(hook)`. `src/stores/shortcuts.ts` has no `leader k` entry (letters in use: `a b c d e f g h i l m n o p q r s t u v w x`, `0`, `shift+b`, `shift+f`, `shift+w`; entries look like `{ id, label, keys: "leader x", category, group: "surfaces", keywords, handler }`, `shortcuts.ts:615`). `src/lib/keymap.ts:184` `RESERVED_COMBOS`.
- `src/components/layout/StatusBar.tsx:72` `StatusBar()`; `:279` mounts `<LocalhostPortChips />`, defined at `:807`. `src/components/browser/BrowserToolbar.tsx:29-35` receives `sessionId`.
- `src/stores/toast.ts:18` `toastsAtom`. Browser rows must not toast; the toast rule is FRI-687's `src/lib/ctl/activityToast.ts` (planned).

Crate sources (engine and bindings)
- `tauri-2.11.1/src/webview/mod.rs:1929` `Webview::eval_with_callback`; `:927` `WebviewBuilder::initialization_script_for_all_frames`; `:688` `on_page_load`; `:963` `data_directory`; `:1668` `Webview::with_webview(FnOnce(PlatformWebview) + Send)`, which runs the closure on the GTK main thread; `PlatformWebview::inner() -> webkit2gtk::WebView` on Linux.
- `tauri-2.11.1/src/webview/mod.rs:1823`: the ACL check is skipped only when the request origin is local (`plugin_command.is_some() || has_app_acl_manifest || !is_local`); a child at any other origin (including `http://localhost:5173`) is checked against its label's capabilities and has none. The app origin is refused by phase 1's navigation policy.
- `webkit2gtk-2.0.2/src/auto/web_view.rs:1125` `fn snapshot<P: FnOnce(Result<cairo::Surface, glib::Error>) + 'static>(&self, SnapshotRegion, SnapshotOptions, Option<&impl IsA<gio::Cancellable>>, P)`; `enums.rs:3519-3525` `SnapshotRegion::{Visible, FullDocument}`; `flags.rs:424-431` `SnapshotOptions::{NONE, INCLUDE_SELECTION_HIGHLIGHTING, TRANSPARENT_BACKGROUND}`. The callback runs on the main context, so a `oneshot` sender carries the bytes to the async tool body.
- `web_view.rs:2614` `connect_run_file_chooser<F: Fn(&Self, &FileChooserRequest) -> bool + 'static>` (no feature gate); `file_chooser_request.rs:32` `cancel()`, `:60` `selects_multiple()`, `:79` `select_files(&[&str])`.
- `web_view.rs:2649` `connect_script_dialog<F: Fn(&Self, &ScriptDialog) -> bool + 'static>`, gated by feature `v2_24`; `wry-0.55.1/Cargo.toml:58` enables `webkit2gtk/v2_40`, so the feature is on through feature unification. `script_dialog.rs:12-16` `ScriptDialog` is `Shared<WebKitScriptDialog>` with `ref`/`unref`, so the handler can keep a clone after it returns; `:21` `close()`, `:28` `confirm_set_confirmed(bool)`, `:36` `dialog_type()`, `:46` `message()`, `:51` `prompt_get_default_text()`, `:60` `prompt_set_text(&str)`. The object and the `WebView` are `!Send`: they live in main-thread state only.
- wry 0.55.1 connects neither `script-dialog` nor `run-file-chooser` (no match in `wry-0.55.1/src/webkitgtk/mod.rs`), so WebKitGTK's default handlers show native dialogs today.

Planned: phase 1 `browser-child-webview` (re-verify; its plan is being revised)
- `src-tauri/src/browser_webview/` with `registry.rs` (`BrowserWebviewRegistry`: tab id to `{label, session_id, workspace_id, state: Pending|Live, last_url, desired {rect, visible, restore_focus}, last_seq}`), `commands.rs` (`browser_webview_open` idempotent, `_set_bounds`, `_set_visible`, `_navigate`, `_history`, `_close`, `_close_session`, `_close_all`), `policy.rs` (`allow_navigation`, `is_app_origin`, `label_for_tab`), `layout_linux.rs` (host wrapped in a `GtkOverlay` at startup; each child in a `GtkFixed`), `layout_stub.rs`, events `browser:page-event` (loading, url, title, can_back, can_forward) and `browser:child-key`. `on_navigation`, `on_page_load`, `on_new_window` and `on_download` are wired at creation. The registry URL is kept current from `notify::uri` and the back-forward list signals.
- `src/stores/browser.ts`: `BrowserTab` with `render`, `canBack`, `canForward`, `title`; `browserNewTabAction`, `browserNavigateAction`, `browserCloseTabAction`, `browserActivateTabAction`.

Planned: FRI-687 `agent-control-foundation` (stubs exist in the tree; re-verify)
- `src-tauri/src/ctl/registry.rs:12-36` `DestructiveRule::{Always, Never, Depends{when, predicate: fn(&Value, &AgentControlConfig) -> bool}}`, `Precheck`, `CommandSpec { name, summary, args_schema: fn() -> Value, destructive, read_only, executor, timeout_secs, public, precheck }`; `:38` `registry()` (empty stub).
- `src-tauri/src/ctl/authorize.rs:33-42` `Decision::{Refuse(CtlError), Run{destructive, confirm, confirmation_if_run}}` and `decide(spec, args, cfg: AgentControlConfig)` (stub). The design says free mode skips destructive dialogs "except the switch-enabling calls" and that only `help`, `agent-control.status` and `agent-control.set` run while Agent control is off; both rules are tied to `agent-control.set` today.
- `src-tauri/src/ctl/confirm_gate.rs:7` `ConfirmKind::{Switch, Destructive}`; `admit(kind, caller_key, now)`: one pending Switch confirm, a 60 s cooldown after a non-Allow, per-caller and overall caps.
- `src-tauri/src/ctl/host.rs:54-74` `CtlHost { frontend_ready(), frontend_call(command, args, timeout), confirm(prompt: ConfirmPrompt{caller_label, command, args_pretty, why}, timeout, cancel), emit(event, payload), ... }`; `:95-111` `NoopHost`. `ctl/mod.rs:53` `CtlRuntime { host, config, proc_info, confirm_gate, spawn_guard }`.
- Internal frontend commands are `public: false` entries listed in `src/lib/ctl/frontend-commands.json`, with a Rust test that the file equals the set of frontend-executor names and a vitest that each has a handler (design D1 of FRI-687). `ctl/coverage.rs` is the ledger: every Tauri command and shortcut action is covered, pending, not agent-facing or frozen; a new Tauri command without an entry fails its test.
- `agent_activity` table and `ActivityEntry` (`db/agent_activity.rs`), `ctl/activity.rs` `record(ctx, entry)` which emits `ctl:activity` with `read_only`, `src/lib/ctl/activityToast.ts` `shouldToast`.

Spike facts to rely on (measured)
- `eval_with_callback(js, Fn(String))` returns the JSON serialization of the value; a thrown exception and a Promise both return an empty string; the callback runs off the main thread.
- Latencies: 0.15 to 0.5 ms trivial, 1.4 to 10 ms typical snapshot, about 300 ms cold heavy page; click 1.9 ms; type 2.7 to 8.4 ms.
- Native value setter plus `input` event updates a React controlled input (verified through the submitted state); the submit event produced by a click has `isTrusted=true`; `execCommand("insertText")` works on a plain `contenteditable`.
- An eval into a hidden child works; layout, snapshot, chooser and dialog behaviour of a non-displayed child were NOT measured (gates G1 to G3).
- Agent actions left host focus unchanged.

## Requests to phase 1 (extension points this change needs)

Phase 1 is being revised by another agent, so this change does not edit its files. It adds new files under `browser_webview/` and needs these hooks; if the revision does not expose them, the first task of group 5 adds them as additive edits and the conflict is resolved by rebasing over phase 1.
1. A `Parked` value next to Shown and Hidden in the registry's `desired.visible`, plus `agent_leases: u32` on the entry, and the layout `apply` reading both through a pure `effective_visibility`.
2. A creation extension point in `browser_webview_open`: the builder call site passes the runtime script to `initialization_script_for_all_frames` and, after `add_child`, calls `browser_agent::engine::attach(&webview, tab_id, session_id, &shared)` inside the same main-thread closure.
3. A registry method `ensure_live(tab_id)` (create with the parked state and a default 1280 by 800 rectangle when no rectangle is known), callable without the panel being shown, using the same `insert_pending` idempotency.
4. A `wait_load(tab_id, timeout)` helper over the `loading` flag that `browser:page-event` already carries, and `page_url(tab_id)` over the registry URL.

## Execution order

1. Group 1 gates G1 to G3 (throwaway measurements, not committed).
2. Pure Rust core with Red tests first: `access.rs`, `error.rs`, `redact.rs`, `shape.rs`, `key_spec.rs`, `tabs.rs`, `dialogs.rs`, `uploads.rs`, `screenshot.rs`, `visibility.rs`.
3. Host trait and fake; the runner; the tool bodies in `mcp/browser_tools.rs`; the `dispatch` arm; `tool_definitions` entries; the image result helper; update the existing tests.
4. Runtime script and its pure-function tests.
5. Wiring: `lib.rs` (state, commands, `DaemonContext`), runtime injection in `browser_webview_open`, tab handlers and commands.
6. ctl command `browser.access-set` and the FRI-687 generalizations.
7. Frontend: store, pure helpers (Red first), toolbar toggle and pill, strip, chip, shortcut, docs.
8. Activity recorder hookup.
9. Slice B engine hooks (Linux): `Parked`, `ensure_live`, dialogs, chooser, snapshot.
10. Verification and walk.

Slice A is steps 2 to 8 minus the engine-backed tools (they return `browser_unavailable` through the stub until slice B). Slice B is step 9 and the engine-backed halves of `browser_screenshot`, `browser_upload` and `browser_dialog`.

## Plan

### Phase A. Gates (task group 1)

Run on a dev build with phase 1 merged and FRI-687 merged. Throwaway code, not committed; record numbers and the verdict in `design.md` D9 and D10.
- G1 layout: create a child (a) hidden from the start, (b) shown then `hide()`n, (c) parked at a negative offset in the `Fixed`; for each, eval `[innerWidth, innerHeight]` and a snapshot node count of a local fixture page, then call `WebViewExt::snapshot` (`Visible` and `FullDocument`) and check the surface is not blank. Also create a child with the browser panel closed. Result chooses: `hide()` enough for (b), `Parked` needed for (a), and whether `snapshot` works parked.
- G2 chooser: on the fixture page run an eval-triggered `input[type=file].click()` with `connect_run_file_chooser` connected; record whether the signal fires; call `select_files` and read `input.files`. The result decides whether the `DataTransfer` fallback is exercised often or rarely; it ships either way.
- G3 dialogs and evaluate: connect `connect_script_dialog`, return true, keep a ref, answer 2 seconds later from another call, and confirm the page continues with the answer (`alert`, `confirm`, `prompt`, `beforeunload`). On a page served with `Content-Security-Policy: script-src 'self'`, eval a literal `(function(){ return 1+1 })()` and an `eval("1+1")` to confirm the first works and the second does not (so literal placement is required).

### Phase B. Pure core (`src-tauri/src/browser_agent/`)

New module declared in `lib.rs` next to `mod browser;`. Test files are declared from `mod.rs` with `#[cfg(test)] mod x_tests;`.
- `access.rs`: `BrowserAgentAccess` with `is_on(session)`, `set(session, bool)`, `remove(session)`, `stop(session) -> StopReport`, a `generation` counter per session that in-flight calls capture so Stop invalidates them, `touch(session, now)` and `indicator(session, now) -> Idle | Active` with the 3-second tail; the clock is a parameter.
- `error.rs`: `ToolError { reason, message, hint }` with a constructor for every reason in the spec's error-envelope scenario; `browser_access_disabled` carries the hint with the ctl command text.
- `redact.rs`: `args_summary(tool, args) -> String` per the spec (length-only for `text`, `value`, dialog `text`; `<1 char>` for a single printable key; evaluate code at 160 characters plus length; URL without query and fragment; upload paths at 120 characters; other arguments cut at 80).
- `shape.rs`: `shape_snapshot(raw) -> Result<Value, ToolError>` re-parses the runtime JSON, enforces 300 nodes, 80-character names, 6000 characters of text, 64 KiB, sets `untrusted: true`, `truncated`, drops any field outside the whitelist; `shape_console`, `shape_evaluate` (64 KiB cut).
- `key_spec.rs`: `parse_key(&str) -> Result<KeySpec, KeyError>` for the `browser_press_key` grammar.
- `tabs.rs`: `AgentTargets` (`session -> tab_id`), `resolve_target(session, user_active, tabs, agent_target) -> Result<TabRef, ToolError>`, the rules of the target-tab requirement.
- `dialogs.rs`: `DialogSlot` pure state (per tab: held `DialogInfo`, `held_since`, `answer`, 60-second expiry with an injected clock) and the `needs_page(tool) -> bool` table that decides `dialog_open`.
- `uploads.rs`: `validate_paths(paths, disallowed_roots, fs: &dyn FileProbe) -> Result<Vec<PathBuf>, ToolError>` (absolute, regular file, at most 50 MiB, at most 10, outside Nergal's data and config directories), `ChooserArms` (per tab, TTL 10 seconds, injected clock).
- `screenshot.rs`: `plan_output(src_w, src_h, full_page, element_rect) -> CropPlan`, `scale_to(max_side = 1568)`, the PNG-or-JPEG rule (1.5 MiB), and pure conversion of ARGB32 premultiplied bytes to RGBA.
- `visibility.rs`: `effective_visibility(desired, leases) -> Visible | Hidden | Parked`.

### Phase C. Host trait, runner, tools and dispatch

- `browser_agent/host.rs`: `trait BrowserAgentHost: Send + Sync` with `eval(tab_id, js) -> BoxFuture<Result<String, HostError>>`, `page_url(tab_id) -> Option<Url>`, `tabs_list(session) -> Result<Vec<TabInfo>>`, `tab_open(session, url) -> Result<TabInfo>`, `tab_close(session, tab_id)` (these three go through `CtlHost::frontend_call` and need `frontend_ready()`), `ensure_live(tab_id)`, `lease_park(tab_id) -> Lease` (RAII), `navigate`, `history`, `wait_load`, `snapshot_png(tab_id, region) -> Result<PngBytes>`, `arm_chooser(tab_id, paths)`, `dialog_info(tab_id)`, `dialog_answer(tab_id, answer)`, `emit_state`. `NoopBrowserAgentHost` returns `browser_unavailable`; `FakeBrowserAgentHost` is scripted for tests.
- `browser_agent/runner.rs`: `run_tool(parts, session, name, args) -> Result<ToolOutput, ToolError>` in this order: identity, permission, per-session lock (`tokio::sync::Mutex` with a 5 second `timeout` for `busy`), generation capture, argument validation (schema, then per-tool rules such as `parse_key`, `validate_paths`), target tab, held-dialog check (`needs_page`), park lease when the tab is not displayed, the engine or eval call with its timeout mapped to `page_unresponsive`, result shaping, indicator `touch`, activity record. After each await it re-checks the generation and returns `stopped` when Stop bumped it. `ToolOutput { json: Value, image: Option<ImagePart> }`.
- `mcp/browser_tools.rs`: `browser_tool_definitions() -> Vec<Value>` (eighteen entries, each with the untrusted-content sentence, input schemas with `additionalProperties: false`, annotations per the spec table) and `call(ctx, identity, name, args)`.
- `mcp/mod.rs`: append `browser_tool_definitions()` to `tool_definitions()` after the existing 15; add `pub browser: Arc<dyn BrowserAgentHost>` to `DaemonContext` (`:85-93`) and `test_ctx` (`:984`, `NoopBrowserAgentHost`); add one `dispatch` arm: names starting with `browser_` go to `browser_tools::call` (before the catch-all of the `match name`); add `tool_ok_with_image(id, value, mime, data)` next to `tool_ok` (`:203`); update `tools_list_returns_directory_and_messaging_tools` (`:1014`) to the 33-name list.
- `mcp/annotations_tests.rs:7-26`: add `browser_snapshot`, `browser_screenshot`, `browser_console` to `READ_ONLY_LOCAL` and the fifteen action tools to `STATE_CHANGING`.
- `lib.rs:955`: construct `AppBrowserAgentHost { app, registry, access, ctl_host, engine }` (it reaches the main webview with `get_webview("main")` and emits with `emit_to("main", ...)`; it never calls `get_webview_window`, which returns `None` once a child exists) and pass it into `DaemonContext`.

### Phase D. Runtime script (`browser_agent/runtime.js`)

One IIFE. Rust replaces a placeholder with the per-webview random global name (16 hex characters from a CSPRNG the repo already depends on; confirm which crate before writing the task) and injects it in `browser_webview_open` through `.initialization_script_for_all_frames(script)`. Entries: `snapshot(opts)`, `info(ref)`, `rect(ref)`, `click(ref, {button, double})`, `hover(ref)`, `type(ref, text, {append, submit})`, `fill(fields, submit)`, `select(ref, values)`, `press(key, ref)`, `scroll(ref, direction)`, `drag(from, to)`, `find({text, text_gone, selector})`, `console(after, level, limit)`, `attachFiles(ref, files)`, `run(token, thunk)` and `poll(token)` for evaluate, `url()`. Each returns a JSON string. The closure captures originals of `Array.prototype`, `JSON`, `Object` methods and `HTMLInputElement.prototype`'s value setter at install time so later page monkey-patching does not change them. The console wrapper installs before page scripts because the script runs at document start. Pure parts (role from tag and ARIA, accessible name order, visibility test, ref assignment, truncation, key parsing defaults, event sequences) take element-like objects, so vitest tests them with recording fakes in node (`src/lib/browser/runtimeCore.test.ts` imports the same file through a tiny loader that evaluates it with a fake `window`). Real-engine behaviour (React fields, `contenteditable`, layout, CSP) is covered by the walk and by the fixture page `scripts/browser-agent-fixture/index.html` (self-contained, no network).

`browser_evaluate` is the one place Rust builds an eval string from agent text: the code is placed literally inside `(function(){ try { var __f = function(){ CODE }; return RUNTIME.run(TOKEN, __f) } catch(e) { return RUNTIME.err(e) } })()`. The token and runtime name are Rust-generated; the code is the agent's own.

### Phase E. Tabs through the frontend bridge

- Internal frontend commands (`public: false`, `executor: Frontend`) in `ctl/registry.rs` and `src/lib/ctl/frontend-commands.json`: `browser.tabs-list`, `browser.tab-open`, `browser.tab-close`. Handlers in `src/lib/ctl/handlers.ts` call the same store actions as the user (`browserNewTabAction`, `browserCloseTabAction`; list reads `browserSessionsAtom`). They return `tab_id`, `url`, `title`, `active` (the user's tab).
- `AppBrowserAgentHost::tab_open` creates the tab through the bridge, then `ensure_live(tab_id)` and `navigate`. `tab_close` calls the bridge and then `browser_webview_close(tab_id)`.

### Phase F. Tauri commands and events

Registered next to the phase 1 browser commands in `generate_handler!` (`lib.rs:805-811` block): `browser_agent_access_set(session_id, enabled)` (also called with `false` from the `onSessionPruned` hook), `browser_agent_access_get(session_id)`, `browser_agent_stop(session_id)`. Event (`emit_to("main", ...)`): `browser:agent-state {session_id, enabled, state: idle|active, tab_id?}`. No approval command or event exists.

### Phase G. Stop chord

`browser.rs`: new `browser_agent_stop_chord_register` and `_unregister` functions (not part of the static `RESERVED_SHORTCUTS` set, which is registered as a block at `:102`). `browser_agent::access` calls them through the host when state enters `Active` and when it returns to `Idle`. The handler calls `access.stop`, which also calls `dialogs.dismiss_all(session)` and `ChooserArms.clear(session)`. Red test: the chord string parses with the global-shortcut `Shortcut` parser.

### Phase H. ctl command and the FRI-687 generalizations

- `ctl/commands/browser.rs`: executor for `browser.access-set` (resolves the target session, defaults to the caller's, `unknown_session`, `invalid_args` for an external caller with no `session`; writes `BrowserAgentAccess`; emits `browser:agent-state`). Registry entry: `destructive: Depends` with `switch_enabling`, `read_only: false`, `reachable_while_off: true`, `args_schema` per the spec.
- In FRI-687 files, behind Red tests in their own test files: `CommandSpec` gains `reachable_while_off: bool` and `switch_enabling: Option<fn(&Value, &SwitchContext) -> bool>` (`registry.rs:26`); `authorize::decide` takes `&SwitchContext { agent_control, browser_on: HashSet<String>, caller_session }` built by `execute` (`authorize.rs:42`); free mode skips a destructive dialog unless `switch_enabling` holds; the "off" refusal skips entries with `reachable_while_off`; `ctl/confirm_gate.rs` is used unchanged with `ConfirmKind::Switch`.
- The FRI-687 test that lists the first command set (and `help`) now expects 15 names including `browser.access-set`; `ctl/coverage.rs` gets `browser_agent_access_set` covered by `browser.access-set` and the other new Tauri commands as `NotAgentFacing` with a reason.

### Phase I. Frontend

- `src/stores/browserAgent.ts`: `browserAgentMapAtom = sessionScopedMapAtom<{enabled, state, since}>()`, listener for `browser:agent-state`, actions `setAgentAccessAction`, `stopAgentAction`, and an `onSessionPruned` hook that calls `browser_agent_access_set(session, false)`.
- `src/lib/browser/agentIndicator.ts` (pure): `indicatorView(state, now) -> {pill, strip, chip, label}` with the 3-second tail. Tests.
- `BrowserToolbar.tsx`: "Agent access" toggle with the caption of the spec and the pill; a 2-pixel strip above the page area in `BrowserPanel.tsx` (outside the slot).
- `StatusBar.tsx`: `BrowserAgentChip` next to `LocalhostPortChips` (`:279`): shows when state is `active`, with a Stop button.
- `stores/shortcuts.ts`: entry `{ id: "browser-agent-stop", label: "Stop Browser Agent", keys: "leader k", category: "panel", group: "surfaces", ... }`; verify against `src/lib/keymap.ts:184` `RESERVED_COMBOS` and `docs/shortcuts.md`, and update `docs/shortcuts.md`, `docs/patterns.md` §1 and `docs/architecture.md` in the same change.
- `src/lib/ctl/activityToast.ts` `shouldToast` returns `false` for `source === "browser"`.

### Phase J. Activity recorder hookup

`browser_agent/activity.rs`: `record_call(ctx, entry)` calling FRI-687's `ctl::activity::record` with `transport: "mcp"`, `confirmation: "not_needed"`, `destructive` 0 and `source: "browser"` in the `ctl:activity` payload. If FRI-687 is not merged, define `trait ActivityRecorder` here with a no-op default and leave the log tasks open.

### Phase K. Engine hooks, Linux only (slice B)

`browser_agent/engine_linux.rs` with `engine_stub.rs` for other targets (returns `browser_unavailable`); `browser_webview/agent_hooks.rs` holds `Parked`, `ensure_live` and the lease glue.
- `attach(webview, tab_id, session_id, shared)` inside phase 1's creation closure: `connect_script_dialog` (returns false when `shared.access.is_on(session)` is false; otherwise records `DialogInfo` in the shared `DialogSlot`, keeps the `ScriptDialog` clone in a main-thread `thread_local` map by id, notifies waiters, returns true) and `connect_run_file_chooser` (reads `ChooserArms`; armed and on: `select_files` or `cancel`, return true; else false).
- `dialog_answer(tab, answer)` runs `with_webview`, finds the id in the `thread_local` map, calls `prompt_set_text` or `confirm_set_confirmed`, then `close()`, removes the entry.
- `snapshot_png(tab, region)` runs `with_webview(|pw| pw.inner().snapshot(region, SnapshotOptions::NONE, None::<&gio::Cancellable>, cb))`; `cb` converts the surface (`cairo::ImageSurface::try_from`), copies the pixels to RGBA, encodes with the `image` crate on a blocking thread and sends the bytes through a `oneshot`. A callback error or a non-image surface becomes `snapshot_failed`.
- Parked layout: `layout_linux.rs` `apply` reads `effective_visibility(desired, leases)`; `Parked` places the child's `Fixed` at `(-(w + 64), 0)` with `set_size_request(w, h)` and shows it, so it is allocated and clipped.

## Per-phase risk

- Phase A [gates change the plan] -> each gate has a stated fallback in `design.md` Risks (parked layout, `DataTransfer` upload, answer-at-once dialogs).
- Phase B [shaping or redaction disagrees with the spec] -> table-driven tests taken from the spec scenarios.
- Phase C [new `DaemonContext` field breaks every test constructor] -> only `test_ctx` and `lib.rs:955` build it; run `cargo test` after adding the field before writing tools.
- Phase C [lock held across a long wait] -> the per-session lock is held through `browser_wait` and `browser_evaluate` by design (one action at a time); their own timeouts bound it; Stop bumps the generation and releases waiters.
- Phase C [image result breaks `isError`/content assumptions of existing tests] -> `tool_ok_with_image` is a sibling; `tool_ok` is untouched.
- Phase D [page monkey-patches built-ins] -> originals captured at install; documented residual risk.
- Phase D [runtime throws inside the page] -> every entry is wrapped; an empty callback string is `page_unresponsive` (`script_error` for evaluate).
- Phase D [evaluate code with a syntax error is indistinguishable from a thrown error] -> both map to `script_error`; the message says which causes are possible.
- Phase E [bridge not ready, so tab tools fail] -> `browser_unavailable` with a hint; the action tools that only need the registry still run with the last known target.
- Phase F [permission toggled from two surfaces at once] -> `access.set` is the single writer and emits one state event; the frontend renders from the event.
- Phase G [chord does not parse or collides] -> parse test; fallback chord recorded in docs.
- Phase H [FRI-687 changes land differently than the stubs] -> the three generalizations are small, test-first, and listed; re-verify the "(planned)" facts first. [Cooldown shared with `agent-control.set`] -> accepted and documented: one pending switch-enabling dialog for the whole app, and one cooldown.
- Phase H [`reachable_while_off` weakens the "Agent control off" promise] -> the command only ever asks the user; it cannot run anything else; stated in the spec scenario.
- Phase I [toggle copy hides what is granted] -> the caption text is fixed in the spec and tested.
- Phase J [FRI-687 not merged or the API differs] -> trait seam; leave tasks open.
- Phase K [GTK call off the main thread] -> every GTK touch is inside `with_webview` or `run_on_main_thread`; a debug assertion on `gtk::is_initialized_main_thread()`.
- Phase K [a held `ScriptDialog` is never released] -> 60-second expiry, Stop, permission off and tab close all dismiss through the same function; a test counts held dialogs after each.
- Phase K [handler borrows state that is not `Send`] -> only `DialogInfo`, the arms and `Arc<BrowserAgentAccess>` cross threads; `ScriptDialog` and the `WebView` stay in a main-thread `thread_local`.
- Phase K [`Parked` child appears on screen] -> negative offset plus a walk row that checks no stray widget shows while an agent acts on a hidden tab.
- Overlap with `browser-child-webview`: `registry.rs`, `layout_linux.rs`, `commands.rs` (the three requests above). Overlap with `agent-control-foundation`: `ctl/registry.rs`, `ctl/authorize.rs`, `ctl/coverage.rs`, `mcp/mod.rs`, `lib.rs`. Append, never reorder; take the later change's rebase.
