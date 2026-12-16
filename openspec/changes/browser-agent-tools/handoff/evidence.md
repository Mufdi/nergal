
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

## Build (FRI-697, Rust)

- Made green: the 14 Red tests of `wait_evaluate_tests.rs` (2), `inject_tests.rs` (5), `lease_tests.rs` (4) and `user_scripts_tests.rs` (3). Locked files untouched.
- Tasks marked: 3.5, 3.6, 3.9 (engine half), 4.5, 4.6. Left open on purpose: 5.5 (`cairo-rs` is added with its first use in sub-issue 3; `javascriptcore-rs = "1.1"` is in), 9.3 (its sub-issue 2 edits are in; `ensure_live` lives in `app_host.rs` `make_live` instead of the planned `ensure_live.rs` and has no Red test, which is 9.1, sub-issue 3), 9.4 and 4.1 to 4.4, 4.7 (TS owner).
- Built: `BrowserAgentHooks::user_scripts` (runtime in world `nergal-agent`, console recorder in the main world with a fresh 16-hex name per view from `uuid` v4, stored through `set_console_name`) and `on_created` (a second `web-process-terminated` handler that bumps `BrowserAgentShared::crash_seq`); `BrowserAgentShared` console names and crash counters; registry `add_lease` / `release_lease` (atomic, saturating; `set_agent_leases` and `agent_leases` are now `cfg(test)`); `create_child` fills `CreateSpec.user_scripts`; `layout_linux.rs` per-view `UserContentManager` through `WebView::builder()`, scripts added before `load_uri`, `on_created` after the `VIEWS` insert, and `with_view(app, label, f)` over `run_on_main_thread`; `engine_linux.rs` `call` (cancel on drop of the future through a `gio::Cancellable`, JSC result conversion with `is_undefined()` to `Undefined`, a string result of a runtime or console call handed over as its raw text, everything else through `to_json`) with `engine_stub.rs` for other targets; `AppBrowserAgentHost` `call_async` (waits up to 5 s for the first commit, then `NoRuntime`), `ensure_live` (`Live` idempotent, `Pending` waits, `Dormant` recreates, an unbuilt tab is opened from the mirror hidden with a lease, an epoch change closes it again), `hold_lease` / `release_lease` (one registry count per tab however often the runner asks, followed by `apply_current` so the layout re-reads `effective_visibility`), `crash_seq` and `console_recorder` from the shared state.
- `browser_evaluate`: the engine call is cancelled at `timeout_ms` (was `timeout_ms + 2 s`). Two unlocked round-1 tests encoded the old limit (`review_fixes_r1_tests.rs`) and now assert the settled reading.
- Crash counter replaces the rising-edge flag: the first crash during an action reports "the page crashed".
- `runtime_value` now maps `no_file_chooser` (own reason) and `no_runtime` (`page_unresponsive`, "the page has no runtime yet") besides `stale_ref`, `not_actionable`, `invalid_args`.
- Engine facts measured with a throwaway probe on WebKitGTK 2.50.4 (X11), through the real `calls.rs` and `engine_args.rs`, then deleted:
  - The `arguments` dictionary of `call_async_javascript_function` accepts only strings, numbers and nested `a{sv}` dictionaries of them. Booleans, null, maybe types, unit, arrays (`av`, `as`, `ad`, empty or not) and a dictionary holding a boolean fail with "Invalid parameter <name> passed as argument of async function call". The G3 assumption that agent values travel as bare variables does not hold for those types, so `engine_args::prepare` sends one string argument (`__nergalArgs`, the JSON of all arguments) and prepends a constant `const { a, b } = JSON.parse(__nergalArgs);` whose names come from code constants (identifier-checked, otherwise refused). Hostile text (`"); alert(1); (` and U+2028) stays data; the body is unchanged.
  - A body that ends in a `//` comment fails with "SyntaxError: Unexpected end of script": the engine puts the closing brace right after the body. `prepare` appends one newline; verified `return 1 + 1 // add` returns 2. The EngineCall seen by the fake still carries the code verbatim.
  - A call whose document is replaced while it is pending reports "Completion handler for function call is no longer reachable" (mapped to `DocumentGone`). A cancelled call reports "Operation was cancelled". A circular value gives `to_json` `None` (mapped to the `script_error` "cannot be serialized"); a function result gives "Unsupported result type"; `NaN` serializes to `null`; `return null` gives `null`.
  - `runtime.js` and `console.js` on `scripts/browser-agent-fixture/index.html`: `snapshot` returns the nodes, a stale ref returns `stale_ref`, the console read with `level` null returns the three load messages, and `typeof __nergalAgent` is `undefined` in the main world.
- New unlocked tests: `engine_args_tests.rs` (3, Linux), `runtime_reason_tests.rs` (2: reasons, crash counter). 
- Checks: `cargo clippy --all-targets -- -D warnings` clean (only the existing unused `pulldown-cmark` manifest warning); `cargo fmt --check` clean; `cargo test` 4201 passed, 0 failed, 6 ignored (the kitty timing bounds).
- Walk-only (engine behaviour a unit test cannot show): a lease on a hidden or panel-closed tab parks the page and a snapshot, click and type still work (W9); `ensure_live` of a never-built tab and of a `Dormant` one in the real app; the iframe case and the persistence of the isolated world across a navigation (not measured); Stop during a pending `browser_evaluate` cancels the engine call; a web process crash during an action reports "the page crashed".
- `work-gates.sh 44703d22 browser-agent-tools`: 5 WARN (manifest: this build adds only `javascriptcore-rs = "1.1"`, already in the lock through `webkit2gtk`, so `Cargo.lock` gains one dependency edge and no package), 6a PASS, 6b WARN (the two `allow(dead_code)` lines are in earlier commits of the range, in test-only host fakes; this build adds none and removes the ones on `user_scripts`, `on_created`, `session_id`, `add_lease`, `release_lease`), 6c PASS, 6d PASS, 2 PASS (28 locked files unchanged), B5 REQUIRED for `review_fixes_r2_security_tests.rs`, a file from an earlier round that this build did not touch.

## Verify r2 (FRI-696)

- Important, `loading` stuck after a fragment or `pushState` step: `layout_linux.rs` now connects `connect_is_loading_notify` to `emit_page_event`, so registry `loading` follows the engine and `runner.rs` `await_load` sees it fall. `loading_follow_tests.rs` pins the seam (a same-document navigation with loading true then false ends with `loading` false); the notify hookup itself is walk-only (fragment navigation and a history step over `pushState` entries must return `loaded:true`, not `page_unresponsive` after 20 s).
- Nit, popup after Stop: `BrowserAgentShared::tab_opened` returns at once when the session permission is off, so no target and no pin. `popup_after_stop_tests.rs` (2).
- Nit, `close_orphan` after Stop: `open_in_new_tab` checks the permission and the generation after `begin` and before building the `tab_open` future, and returns `stopped` without ever running it. No unit test: a Stop that lands between the lock and the guard cannot be staged through the fake without a hook inside `run_tool`; walk row: Stop pressed during a `browser_navigate new_tab` leaves no tab behind.
- Nit, `BrowserToolbar.tsx`: `reportAgentFailure` moved above the `normalizeUrl` comment block. `tsc --noEmit` clean.
- Checks after these edits: clippy clean, fmt clean, `browser_agent::` and `browser_webview::` tests 354 passed.

## Re-verify r2 (FRI-696)

- Re-verify closed the four verify-r2 findings and found one new Important: the `is-loading` notify that closed the fragment case lowers `loading` when the web process dies, so `await_load` read `load_seq` first and reported a crash mid-navigation as `loaded:true`. `runner.rs` `await_load` now checks `crash_seq` before `load_seq` on every poll. Test `runtime_reason_tests.rs` `a_crash_during_a_navigation_is_not_reported_as_loaded` (crash and load raised in the same tick).
- Nit: `loading_follow_tests.rs` renamed to `the_sink_lowers_loading_when_a_page_event_says_the_load_ended`, which is what it tests; the notify hookup stays walk-only.
- Walk rows: a fragment navigation and a history step across `pushState` entries return `loaded:true`; Stop during `browser_navigate new_tab` leaves no tab; killing the web process during a slow `browser_navigate` returns `page_unresponsive` "the page crashed".
- Checks: full `cargo test` with the FRI-698 Red files present: every failure is in the new Red files; this test passes.

## Fixes r1 (FRI-697)

What changed: the Stop during `ensure_live` lease and hidden view (`app_host.rs` `make_live_under` with the call's generation, `lease_settle.rs`); `browser_type` writes the whole value once on number, date, time, month, week and datetime-local inputs; Enter outside a form returns ok; a 250 ms crash grace after `DocumentGone`; the recorder name is the constant `__nergalConsole` (spec scenario, D3, W8, tasks 4.6 and implementation phase D updated); `browser_evaluate` returns only the recorder's `capture` result, wrapped in the engine layer (`calls::evaluate_script`, `engine_linux::evaluate`, host trait `evaluate_async`); `DocumentGone` only when the whole engine message equals the sentence (`engine_error.rs`); one `RUNTIME_WORLD`; no call-kind switch (every engine call returns one string); adjacent inline text nodes join without spaces; stale comment removed. Design Revision 3 records it.

Readings chosen:
- The console read is cut at 1 MiB inside the page (`readCapped`, `truncated: true` on an empty read when exceeded), not 64 KiB, because locked `consoleCore.test.ts` reads 200 x 500 characters.
- The evaluate wrapper lives in the engine layer, not in `evaluate_call`: locked `wait_evaluate_tests.rs` asserts the host-level body equals the agent's code. The default `evaluate_async` keeps that for every fake.
- The `DocumentGone` rule is the whole message, not the glib domain: design D3 records that every engine failure arrives in `WebKitJavascriptError`, so the domain cannot tell a vanished document from a page exception. Re-check on the G3 rig whether the engine's own error has a distinct code.
- No `timeout_ms + 2 s` backstop was added: the tool returns at `timeout_ms` and never awaits the cancel (locked test `a_promise_that_never_settles_returns_page_unresponsive_about_at_timeout_ms` asserts under 2 s). The spec sentence says that.

Checks: `cargo test`: 4224 passed, 79 failed (the 77 FRI-698 Red failures plus 2 locked tests that pin per-view recorder names: `inject_tests::recorder_name_is_not_fixed`, `inject_tests::a_recreated_tab_gets_a_new_recorder_name`); `a_recreated_dormant_tab_gets_new_scripts_and_a_new_recorder_name` in `hooks_tests.rs` already fails before its name assertion (FRI-698 Red) and conflicts after it. `pnpm test`: 289 files, 2593 tests passed. `tsc --noEmit` clean, `clippy --all-targets -D warnings` clean, `cargo fmt --check` clean, `openspec validate browser-agent-tools` valid.

Walk-only: W8 gained a row to kill the tab's web process during an action and expect "the page crashed" (the crash-signal timing is a hypothesis the fake cannot measure); a real page whose getter returns a huge string through `browser_evaluate` should come back truncated without the app growing.

## Rulings r1 (FRI-697)

1. The orchestrator edited and re-locked `inject_tests.rs` (`recorder_name_is_the_same_in_every_view`, `a_recreated_tab_keeps_the_recorder_name`) and `hooks_tests.rs` (`a_recreated_dormant_tab_gets_new_scripts_and_keeps_the_recorder_name`) for the constant recorder name.
2. The console read is bounded before it crosses into the main process with its own 1 MiB limit (`readCapped`, `truncated` flag); the 64 KiB cap stays for evaluate.
3. Accepted: the `DocumentGone` rule is the whole message (the glib domain cannot separate the cases), and no `timeout_ms + 2 s` backstop exists because the tool returns at `timeout_ms`.
