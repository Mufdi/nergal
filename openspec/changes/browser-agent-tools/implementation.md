# Implementation Plan: browser-agent-tools

> Grounded in current codebase (branch `mufdidev/fri-678-terminal-capabilities`), symbols verified 2026-12-12 against today's tree. This change builds AFTER `browser-child-webview` (phase 1) and after `agent-control-foundation` (FRI-687) land. Symbols of those two changes are cited from their `implementation.md` and are marked "(planned)": re-verify them against the merged code before the first task. Behaviour of eval, callbacks and layout comes from the 2026-12-12 spike (WebKitGTK 2.50.4, tauri 2.11.1). No code is written here.

## Verified codebase facts (do not re-assume)

Today's tree
- `src-tauri/src/mcp/mod.rs:85-93` `DaemonContext { db, agents, delivery: Arc<dyn SessionDelivery>, worktree_gate }`, `Clone`. It is built in production at `src-tauri/src/lib.rs:949-957` (inside the MCP spawn block, with `AppBridge::new(mcp_app)` for `delivery`) and in tests at `src-tauri/src/mcp/mod.rs:901-910` (`test_ctx`).
- `src-tauri/src/mcp/mod.rs:236` `tool_definitions() -> Vec<Value>` returns 15 entries in a fixed order, each with `name`, `description`, `inputSchema` and `annotations`. `src-tauri/src/mcp/shim.rs:161` builds the degraded `tools/list` from the same function, and `shim.rs:231` asserts equality, so a new tool needs no shim edit.
- `src-tauri/src/mcp/mod.rs:421-440` `dispatch(ctx, identity, enabled, req)`; `tools/call` returns `MCP_DISABLED` when `!enabled` (`:431-441`), then matches `name` (`:448` `Some("whoami")` onward). `UNIDENTIFIED_MESSAGE` is at `:739`; tools that need a caller return `err(.., INVALID_PARAMS, UNIDENTIFIED_MESSAGE, None)` when `identity` is `None` (for example `send_to_session`).
- `src-tauri/src/mcp/mod.rs:742` `ConnIdentity`; `handle_connection` at `:810` resolves `identity` on every frame and reads `Config::load().mcp_server_enabled` per frame (`:853`).
- `src-tauri/src/mcp/mod.rs:930-955` test `tools_list_returns_directory_and_messaging_tools` asserts the exact 15-name list and `tools == tool_definitions()`.
- `src-tauri/src/mcp/annotations_tests.rs:7-26` holds three arrays (`READ_ONLY_LOCAL` of 8, `READ_ONLY_OPEN_WORLD` of 2, `STATE_CHANGING` of 5) that must equal the spec table one to one. `:48-53` `codex_auto_needs_approval` mirrors Codex 0.171's `auto` rule (missing hint = worst case).
- `src-tauri/src/mcp/delivery.rs:39` `trait SessionDelivery: Send + Sync` is the pattern for a test seam on the live app; `NoopDelivery` is the test impl used at `mod.rs:907`.
- `src-tauri/src/notify.rs:44` `pub fn send(app, title, body)` is the shared desktop-notification helper (Linux via `notify-send`).
- `src-tauri/src/browser.rs:30-44` `RESERVED_SHORTCUTS`; `:101` `browser_register_shortcuts` registers every reserved chord with `unregister` first; `:129` `browser_unregister_shortcuts`. They register the whole static set; the stop chord needs its own register and unregister pair.
- `src-tauri/src/browser.rs:64` `validate_url` (allowed schemes `http`, `https`, `about:blank`).
- `src-tauri/src/lib.rs:518` opens `generate_handler!`; `:800-806` is the `// Live preview browser` block; `.manage(...)` calls for the gate state sit next to `worktree_gate` (`lib.rs:506` per the FRI-687 plan).
- `src/lib/confirm.ts:1-70` `confirm(opts)` renders `body` as HTML ("Callers MUST escape", `:11-14`), supports `destructive` and `enterConfirms: false` (`:25-31`). `src/lib/escapeHtml.ts:5` `escapeHtml`. `src/lib/confirmBodyEscaping.test.ts` is the existing escaping test pattern.
- `src/stores/sessionScope.ts:20-23` `onSessionPruned(hook)`; `:30` `sessionScopedMapAtom` is mandatory for any `Record<sessionId, T>` atom (`:5-7`).
- `src/lib/keymap.ts:184` `RESERVED_COMBOS` (banned combos for rebinding). `src/stores/shortcuts.ts` has no `leader k` entry (letters in use: `0 a b c d e f g h i l m n o p q r s t u v w x`, `shift+b`, `shift+f`, `shift+w`). Leader entries look like `{ id, label, keys: "leader x", category, group: "surfaces", keywords, handler }` (`shortcuts.ts:659`).
- `src/components/layout/StatusBar.tsx:807` `LocalhostPortChips` is the nearest example of a status-bar chip that opens browser UI; `StatusBar()` is at `:72`.
- `src/components/browser/BrowserToolbar.tsx:1-60` is the toolbar to which the toggle and the pill are added; it already receives `sessionId`.
- `src/stores/toast.ts:18` `toastsAtom` (Sileo); the toast rule of FRI-687 lives in `src/lib/ctl/activityToast.ts` (planned).

From the plan of `browser-child-webview` (planned, re-verify)
- `src-tauri/src/browser_webview/` with `registry.rs` (`BrowserWebviewRegistry`: tab id to `{label, session_id, workspace_id, last_url, desired}`), `commands.rs` (`ChildHost` trait, `browser_webview_open`, `_set_visible`, `_navigate`, `_history`, `_close`, `_close_session`), `policy.rs` (`allow_navigation`, `label_for_tab`), `layout_linux.rs`, events `browser:page-event`, `browser:child-focus`. `on_navigation`, `on_page_load`, `on_new_window` and `on_download` are wired at creation in `commands.rs`.
- `src/stores/browser.ts`: `BrowserTab` with `render`, `canBack`, `canForward`, `title`; `browserNewTabAction`, `browserNavigateAction`, `browserActivateTabAction` (`:177` today).

From the plan of `agent-control-foundation` (planned, re-verify)
- Migration `src-tauri/migrations/037_agent_activity.sql` and `src-tauri/src/db/agent_activity.rs` (`ActivityEntry`, `insert_agent_activity`, `list_agent_activity`); columns `ts_ms, transport, caller_kind, caller_session_id, caller_label, command, args_summary, destructive, confirmation, outcome, error_reason, duration_ms`.
- `ctl/activity.rs` `record(ctx, entry)` inserts under `ctx.with_db` and emits `ctl:activity` with `read_only`; `DaemonContext.ctl: CtlRuntime`; redaction in `ctl/redact.rs`; `src/stores/agentActivity.ts` and `src/lib/ctl/activityToast.ts` `shouldToast(entry, lastRefusedToastAt, now)`.

Spike facts to rely on (measured)
- `eval_with_callback(js, Fn(String))` returns the JSON serialization of the value; a thrown exception and a Promise both return an empty string; callback runs off the main thread.
- Latencies: 0.15 to 0.5 ms trivial, 1.4 to 10 ms typical snapshot, about 300 ms cold heavy page; click 1.9 ms; type 2.7 to 8.4 ms.
- Native value setter plus `input` event updates a React controlled input (verified through the submitted state); the submit event produced by a click has `isTrusted=true`; `execCommand("insertText")` works on a plain `contenteditable`.
- An eval into a hidden child works; layout of a hidden child was NOT measured (task 1.1).
- Agent actions left host focus unchanged.

## Execution order

1. Task 1 gate: measure layout of a hidden child (park or hide).
2. Pure Rust core with Red tests: `access.rs`, `classify.rs`, `origins.rs`, `shape.rs`, `redact.rs`, `limits` constants.
3. Host trait and fake; the tool bodies in `mcp/browser_tools.rs`; the `dispatch` arms; `tool_definitions` entries; update the two existing tests.
4. Runtime script and its pure-function tests.
5. Wiring in `lib.rs` (state, commands, `DaemonContext`, runtime injection in `browser_webview` creation, `on_navigation` guard).
6. Frontend: store, pure helpers (Red first), toolbar toggle and pill, strip, status-bar chip, approval dialog, shortcut, docs.
7. Activity recorder hookup against FRI-687.
8. Verification and walk.

## Plan

### Phase A. Gate: hidden child layout (task 1)

On a dev build with phase 1 merged, create a child, `hide()` it, and eval `[innerWidth, innerHeight]` plus a snapshot node count. If both are non-zero, "non-displayed" is `hide()` and nothing else changes. If they collapse, add `Parked` to the phase 1 visibility enum in `browser_webview/registry.rs` (`desired.visible` becomes `Shown | Hidden | Parked`) and a layout call that keeps the widget allocated at a negative offset; the agent action path sets `Parked` before it runs and restores the previous state after. Record the result in `design.md` D9.

### Phase B. Pure core (`src-tauri/src/browser_agent/`)

New module declared in `lib.rs` next to `mod browser;`.
- `access.rs`: `BrowserAgentAccess` with `is_on(session)`, `set(session, bool)`, `remove(session)`, `stop(session) -> StopReport`, a `generation` counter per session that in-flight calls capture, so Stop invalidates them; `touch(session, now)` and `indicator(session, now) -> Idle | Active | Waiting` with the 3 second tail; the clock is a parameter.
- `classify.rs`: `classify(action: Action, page_origin: &Origin, descriptor: &Descriptor, approved: &ApprovedOrigins) -> Verdict::{Run | Ask(AskKind)}`. `Origin` parses scheme, host, port; `is_local(origin)` is true for `localhost`, `*.localhost`, `127.0.0.0/8`, `[::1]`. Sensitive set per the spec: navigate to unapproved, click that `descriptor.kind == Submit`, type with `submit`, type into `Password` or `Payment`.
- `origins.rs`: `ApprovedOrigins` per session: `seed(origins)` at enable time, `allow(origin)`, `contains`, `forget(session)`.
- `shape.rs`: `shape_snapshot(raw: &str) -> Result<Value, ToolError>` re-parses the runtime JSON, enforces 300 nodes, 80-character names, 4000-character text, 48 KiB total, sets `untrusted: true`, `truncated`, and drops any field not in the whitelist (`ref, role, name, value, href, checked, disabled, input_type`).
- `redact.rs`: `args_summary(tool, args) -> String`: `browser_type` logs `{"ref":"e3","text":"<7 chars>"}`; URLs are kept without the query string; other tools log their arguments cut at 80 characters.
- `error.rs`: `ToolError { reason, message, hint }` with constructors for every reason in the spec: `browser_access_disabled`, `unidentified_caller`, `no_browser_tab`, `browser_unavailable`, `invalid_args`, `stale_ref`, `not_actionable`, `approval_denied`, `approval_timeout`, `origin_blocked`, `busy`, `page_unresponsive`, `stopped`.
- Red tests (sibling `*_tests.rs` files): one per spec scenario that is pure: default off, per-session isolation, stop invalidates a captured generation, indicator tail (injected clock), classify table (every row of the sensitive list and the localhost and approved exceptions), `shape_snapshot` limits (500 nodes, 90-character name, 5000-character text, 60 KiB), redaction of typed text and URL query, escape of the approval body in the frontend helper.

### Phase C. Host trait, tools and dispatch

- `browser_agent/host.rs`: `trait BrowserAgentHost: Send + Sync` with `eval(tab_id, js) -> BoxFuture<Result<String, HostError>>`, `page_url(tab_id) -> Option<Url>` (the registry URL phase 1 updates from `notify::uri` and back-forward signals), `ensure_tab(session, url, new_tab) -> Result<TabRef>` (the workspace for the profile is derived from the session in the database by phase 1; the host passes only the session id), `target_tab(session) -> Option<TabRef>`, `navigate(tab_id, url)`, `history(tab_id, action)`, `wait_load(tab_id, timeout)`, `ask_approval(req) -> Decision`, `emit_state(session, State)`. `NoopBrowserAgentHost` (returns `browser_unavailable`) and a scripted `FakeBrowserAgentHost` for tests.
- `browser_agent/runner.rs`: `run_tool(ctx_parts, session, name, args) -> Result<Value, ToolError>` implementing, in order: identity, access, per-session lock (a `tokio::sync::Mutex` per session with a 5 second `timeout` for `busy`), generation capture, target tab, argument validation, classification and approval, the eval call with a 10 second (20 for navigate) `timeout` mapped to `page_unresponsive`, result shaping, indicator `touch`, activity record. After each await it re-checks the generation and returns `stopped` if Stop bumped it.
- `mcp/browser_tools.rs`: the eight `tool_definitions` entries (`browser_tool_definitions() -> Vec<Value>`, each with the untrusted-content sentence, input schemas with `additionalProperties: false`, `annotations` per the spec table) and `call(ctx, identity, name, args) -> JsonRpcResponse`-ready `Value`.
- `mcp/mod.rs`: append `browser_tool_definitions()` to `tool_definitions()` after the existing 15; add `pub browser: Arc<dyn BrowserAgentHost>` to `DaemonContext` (`:85-93`) and to `test_ctx` (`:901-910`, `NoopBrowserAgentHost`); add one `dispatch` arm: names starting with `browser_` go to `browser_tools::call` (placed before the catch-all of the `match name`); update `tools_list_returns_directory_and_messaging_tools` (`:930-955`) to the 23-name list.
- `mcp/annotations_tests.rs:7-26`: add `browser_snapshot` to `READ_ONLY_LOCAL` and the seven action tools to `STATE_CHANGING`.
- `lib.rs:949-957`: construct `AppBrowserAgentHost { app, registry, access, approvals }` (it reaches the main webview with `get_webview("main")` and emits with `emit_to("main", ...)`; it never calls `get_webview_window`, which returns `None` once a child exists) and pass it into `DaemonContext`.

### Phase D. Runtime script (`browser_agent/runtime.js`)

One IIFE. Rust replaces a placeholder with the per-webview random global name (16 hex characters from a CSPRNG that the repo already depends on; confirm which crate before writing the task) and injects it in `browser_webview_open` through `.initialization_script_for_all_frames(script)`. Entries: `snapshot()`, `describe(ref)`, `click(ref)`, `type(ref, text, submit)`, `select(ref, value)`, `scroll(ref, direction)`, `find(text)` (used by `browser_wait`), `url()`. Each returns a JSON string. The closure captures originals of `Array.prototype`, `JSON`, `Object` methods and `HTMLInputElement.prototype`'s value setter at install time so later page monkey-patching does not change them. Pure parts (role from tag and ARIA, accessible name order, visibility test, ref assignment, truncation) are written as functions that take element-like objects, so vitest can test them with hand-made fakes in node (`src/lib/browser/runtimeCore.test.ts` imports the same file through a tiny loader that evaluates it with a fake `window`). Real-engine behaviour (React fields, `contenteditable`, layout) is covered by the walk and by the fixture page `scripts/browser-agent-fixture/index.html` (self-contained, no network).

### Phase E. Navigation guard and page tracking

- Phase 1's layout module exposes a main-frame load hook (`load-changed` `Started` and `Redirected`, with the view `uri`). `NavGuard::check(tab_id, url) -> Decision::{Allow | Stop}` runs there. While the session has an agent action running or finished less than 2 seconds ago, a load to a non-local, unapproved origin returns `Stop` (the layout module calls `stop_loading()`) and stores `origin_blocked` for the running action. The app origin always returns `Stop` for agent navigation (`is_app_origin` from phase 1). Subframes never reach the guard. Outside an action the origin is added to `ApprovedOrigins` (user navigation). `on_navigation` is not used for the guard (it fires for subframes).
- When the permission turns on, `access.set` seeds `ApprovedOrigins` from the registry's `last_url` of every tab of the session.
- `browser_navigate` (agent) runs `validate_url`, `classify`, approval, then `browser_webview_navigate`, `wait_load`.

### Phase F. Tauri commands and events

Registered next to the phase 1 browser commands in `generate_handler!`: `browser_agent_access_set(session_id, enabled)`, `browser_agent_access_get(session_id)`, `browser_agent_stop(session_id)`, `browser_approval_respond(id, allow)`. Events (all `emit_to("main", ...)`): `browser:agent-state {session_id, enabled, state: idle|active|waiting, tab_id?}`, `browser:approval-request {id, session_id, origin, action, element, form_target}`. A page reload command path (the `ctl_frontend_ready` pattern, planned) calls `approvals.reset()` so pending waits resolve denied.

### Phase G. Stop chord

`browser.rs`: new `browser_agent_stop_chord_register` and `_unregister` functions (not part of the static `RESERVED_SHORTCUTS` set, which is registered as a block at `:101`). `browser_agent::access` calls them through `BrowserAgentHost` when state enters `Active` or `Waiting` and when it returns to `Idle`. The handler calls `access.stop`. Red test: the chord string parses with the global-shortcut `Shortcut` parser.

### Phase H. Frontend

- `src/stores/browserAgent.ts`: `browserAgentMapAtom = sessionScopedMapAtom<{enabled, state, since}>()`, listener for `browser:agent-state` and `browser:approval-request`, actions `setAgentAccessAction`, `stopAgentAction`.
- `src/lib/browser/agentIndicator.ts` (pure): `indicatorView(state, now) -> {pill, strip, chip, label}` with the 3 second tail and the "waiting" label. Tests.
- `src/lib/browser/approvalCopy.ts` (pure): `approvalDialog(req) -> ConfirmOptions`, escaping every page-supplied string with `escapeHtml`; never prints typed text. Tests including the `<img onerror>` case.
- `BrowserToolbar.tsx`: "Agent access" toggle with a one-line caption ("Lets this session's agent read and operate pages here, including logins saved for this workspace"), the pill, and a 2-pixel strip element above the page area in `BrowserPanel.tsx` (outside the slot).
- `StatusBar.tsx`: `BrowserAgentChip` next to `LocalhostPortChips`: shows when state is `active` or `waiting`, with a Stop button.
- `stores/shortcuts.ts`: entry `{ id: "browser-agent-stop", label: "Stop Browser Agent", keys: "leader k", category: "panel", group: "surfaces", ... }`; verify against `src/lib/keymap.ts:184` `RESERVED_COMBOS` and update `docs/shortcuts.md` and `docs/patterns.md` §1 in the same change.
- Approval dialog: on `browser:approval-request` call `confirm(approvalDialog(req))` then `invoke("browser_approval_respond", {id, allow})`. Phase 1's overlay rule hides the page while it is open.

### Phase I. Activity recorder hookup

`browser_agent/activity.rs`: `record_call(ctx, entry)` calling FRI-687's `ctl::activity::record` with `transport: "mcp"`, `source: "browser"` added to the `ctl:activity` payload; `src/lib/ctl/activityToast.ts` `shouldToast` returns `false` when `entry.source === "browser"`. If FRI-687 is not merged, define `trait ActivityRecorder` here with a no-op default and leave the log tasks open.

## Per-phase risk

- Phase A [hidden child collapses layout] -> the gate decides; park path is specified.
- Phase B [classification disagrees with the spec] -> table-driven test taken from the spec scenarios.
- Phase C [new `DaemonContext` field breaks every test constructor] -> only `test_ctx` and `lib.rs` build it; run `cargo test` after adding the field before writing tools.
- Phase C [lock held across approval] -> the per-session lock is held through the dialog by design (one action at a time); the 60 second approval timeout bounds it; Stop bumps the generation and releases waiters.
- Phase D [page monkey-patches built-ins] -> originals captured at install; documented residual risk.
- Phase D [runtime throws inside the page] -> every entry is wrapped; the Rust side treats an empty callback string as `page_unresponsive`.
- Phase E [guard blocks legitimate OAuth redirects] -> stated trade-off; the agent navigates to the new origin and asks once.
- Phase F [approval waits survive a reload] -> `reset()` drains to denied; unit-tested with the fake host.
- Phase G [chord does not parse or collides] -> parse test; fallback chord recorded in docs.
- Phase H [dialog body injection] -> escape helper plus test; page text never goes into a dialog unescaped.
- Phase I [FRI-687 not merged or the API differs] -> trait seam; re-verify the "planned" facts first.
- Overlap with FRI-687 and phase 1: both touch `mcp/mod.rs` (`DaemonContext` fields, `dispatch` arms), `lib.rs` (managed state, `generate_handler!`), and the status bar. Append, never reorder; take the later change's rebase.
