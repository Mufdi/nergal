
## Build (FRI-696, frontend)

- Tasks 5.2, 7.1 to 7.7 done; 5.3 left open for the Rust half (the frontend side is in place: `browser_agent_view_set`, `browser_agent_tab_opened`, `browser_agent_session_closed`, `browser_agent_access_set/_get`, `browser_agent_stop`, the `browser.tab-open` and `browser.tab-close` handlers).
- Command arguments as invoked from the frontend (Tauri camelCase): `browser_agent_access_set {sessionId, enabled}`, `browser_agent_access_get {sessionId}` (reads `{enabled, state, dialog?}`), `browser_agent_stop {sessionId}`, `browser_agent_session_closed {sessionId}`, `browser_agent_view_set {sessionId, activeTabId, tabs: [{tab_id, url, title, render}]}`, `browser_agent_tab_opened {sessionId, fromTab, tabId, url}`.
- Events read: `browser:agent-state {session_id, enabled, state, dialog?: {type, message}}` and `browser:agent-new-window {session, from_tab, url}`.
- Internal ctl handlers: `browser.tab-open {session_id, url}` returns `{tab_id, url, title}`; `browser.tab-close {session_id, tab_id}` returns `{tab_id, url, title}`.
- Checks: `pnpm exec tsc --noEmit` clean; `pnpm test` 280 files, 2478 tests passed.

## Build (FRI-696, Rust)

- Tasks marked: 2.1 to 2.6, 2.10, 2.11, 3.1, 3.2, 3.3, 3.7, 3.8, 5.1, 5.3, 5.4, 6.1, 6.2, 6.3, 8.1, 8.2. Left open: 2.12 (`dialogs.rs`, `uploads.rs`, `screenshot.rs` are FRI-698), 3.4 to 3.6 and 3.9 (engine `call`/`call_async`, `engine_linux.rs`, FRI-697), 5.5 (the cairo-rs and javascriptcore-rs dependencies are not used yet).
- `cargo test`: 4098 passed, 0 failed, 6 ignored (the three kitty timing bounds and their release-profile siblings). `cargo clippy --all-targets -- -D warnings` clean, `cargo fmt --check` clean. The 22 locked files are unchanged (gate 2).
- Updated three unlocked pre-existing assertions on the tool-list length (17 to 35): `mcp/ctl_dispatch_tests.rs`, `mcp/ctl_tool_tests.rs`, `mcp/shim_concurrency_tests.rs`. Added the `browser-agent-stop` row to `ctl/commands/ui_actions.rs` (Excluded) and `ctl/coverage.rs`.
- No `#[allow(dead_code)]` kept by this build. The `#[allow(dead_code)]` of `set_agent_leases` in `browser_webview/registry.rs` was removed (the host calls it); `agent_leases` and `set_agent_pin` keep theirs (only FRI-697 and sub-issue 3 read them).
- Phase-1 edits: `browser_webview/commands.rs` (`env_from` and `TauriEmitter` are `pub(crate)`), `browser_webview/hooks.rs` (`NoHooks` removed, `BrowserAgentHooks` is managed in `lib.rs` setup), `browser_webview/registry.rs` (lease setter no longer dead code).
- `AppBrowserAgentHost.ensure_live` and `call_async` return `Unavailable` until FRI-697; `crash_seq` is 0 or 1 from `is_crashed`; the pin plumbing to the registry (`agent_pin`) is not wired yet. The idle ticker wakes on `shared.kick()` and sleeps when `access.has_pending()` is false.
- Anchor drift: `ctl/mod.rs` `run_call` forced-destructive branch now reads `checked.always_ask`; `RUNS_WHILE_OFF` is `[&str; 4]`.
- Races fixed while testing: the runner `guard` checks `tab_exists` before awaiting and is `biased` toward Stop; `lock()` reports `stopped` before `browser_access_disabled`.

## Build (FRI-697, runtime scripts)

- `runtime.js` (isolated world IIFE) implements every Phase D entry: `snapshot`, `info`, `rect`, `click`, `hover`, `type`, `fill`, `select`, `press`, `scroll`, `drag`, `find`, `attachFiles`, `url`. Each returns a JSON string `{ok, ...}` or `{ok:false, error: <reason>, message}` (reasons `stale_ref`, `not_actionable`, `invalid_args`, `no_file_chooser`, `script_error`). The entry object is frozen and defined non-writable, non-configurable on `globalThis.__nergalAgent`.
- `console.js` (main world) takes the per-view name from the `__NERGAL_CONSOLE_NAME__` placeholder, installs one frozen `read(after, level, limit)` object with `Object.defineProperty`, wraps `console.log/info/warn/error/debug` and listens to `error` and `unhandledrejection` through `addEventListener`; built-ins are captured at install time.
- Tests: `runtimeCore.test.ts` 30 and `consoleCore.test.ts` 5 pass. `pnpm test`: 281 files passed, 6 failed (only the FRI-700 Red files: `keymap.test.ts`, `keymapEditorAgreement.test.ts`, `ctl/appearanceHandlers`, `ctl/keymapHandlers`, `ctl/notificationHandlers`, `ctl/domainRefreshIntegrations`), 55 failed tests, 2517 passed. `tsc --noEmit` clean.
- Spec readings chosen:
  - `console.js` `next` is the id of the last entry scanned, an exclusive cursor (`id > after`); ids restart per document and `document` is a random token per install.
  - Strings that reach JSON are made well formed (`toWellFormed`) and cut by code points, because a lone surrogate escape fails `serde_json`; the runtime pre-cuts names at 80, text at 6000, values at 200 and sets `truncated` itself.
  - Password, file, checkbox, radio and button inputs carry no `value` in the snapshot; selects report the selected option labels.
  - `find` returns `{ok:true, met}`; `rect` without a ref reports the viewport box; `scroll` returns the final `scrollX`/`scrollY`; `drag` returns only the six HTML5 drag event names in `fired` and fires `drop` even when `dragover` was not cancelled (best effort).
  - `attachFiles` on a non-file input returns reason `no_file_chooser` (the Rust runner currently maps unknown reasons to `script_error`).
  - Not covered by happy-dom, left to walk rows on the real engine: layout visibility, `scrollIntoView`, `execCommand` paths (contenteditable type/fill/press), `DataTransfer` drag and upload, scroll positions, tab order.

## Gates G1/G2/G3 (2026-12-16)

Measured on WebKitGTK 2.50.4, X11 (GNOME/mutter), probe layout equal to `layout_linux.rs::create_on_main`. Raw tables are in `gate-g12-result.md` (G1, G2, G3 dialog half) and `gate-g3-result.md` (G3 call-path and isolated-world half) in the session work folder (outside the repo).

- G1 PASS for X11: hide is enough for layout, timers and snapshots (all 9 states and the minimized and covered windows non-blank, timer 1 s fired); not enough for requestAnimationFrame and `visibilityState`, which need `Parked`. Parked at x = -10000 gave rAF 9 of 12, other offsets 10 of 10, so a non-left park offset is chosen and re-tested in W9. Minimized flips every child to hidden and stops rAF only, so `window_active()` gates only rAF- or visibility-dependent behaviour. Covered window: no effect. Wayland, other workspace and the OS stop chord under Wayland not measured (walk row W9).
- G2 PASS: an engine-called click fires `run-file-chooser` in both worlds, `select_files` fills `input.files` with one change event; a click not made from an engine call does not fire it.
- G3 PASS: a held dialog answered 2 s later works for alert, confirm, prompt and beforeunload; while held, page calls hang and `load_uri` and `go_back` return but do not navigate until the dialog closes (dismiss first); after a denied beforeunload `view.uri()` keeps the cancelled target.
