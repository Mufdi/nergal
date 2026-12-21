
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

## Build (FRI-698)

- Made green: the 77 Red tests of `dialogs_tests.rs`, `uploads_tests.rs`, `screenshot_tests.rs`, `engine_tools_tests.rs`, `hooks_tests.rs` and `engine_stub_tests.rs`. No locked file was edited and none conflicted with the spec.
- Tasks marked: 2.12, 5.5, 9.3, 9.4. 10.1 to 10.3 are marked too. Left open: 10.4, the walk with the user. 9.3 names `make_live` in `app_host.rs` where the plan said `ensure_live.rs`; the file was never created and `implementation.md` phase K still names it.
- Built, pure: `DialogSlot` (per-tab dialog with its own id, `appeared` future over a `Notify`, `expire`, `release_if`), `needs_page`, `dismisses_dialog(tool, args)`, `dialog_decision`, `dismiss_if_held` and `expire_dialogs`; `validate_paths` over a `FileProbe` (`RealFiles` for the app), `ChooserArms`, `chooser_decision`, `fallback_plan` with an extension table for the MIME type; `plan_output`, `scale_to`, `pick_format`, `argb32_to_rgba` and `render` (crop, resize, PNG, JPEG quality 80 when the PNG is above 1.5 MiB).
- Built, host and runner: `BrowserAgentShared::hold_script_dialog` / `on_script_dialog` / `on_file_chooser` / `native_dialog_recent` / `held_dialog_of`; the trait defaults `release_held_dialogs` and `clear_armed_choosers`; `state_payload` and `browser_agent_access_get` carry `dialog` while one is held; the runner's `dialog_open` gate, the dialog race inside every engine call (an action that raises a dialog returns `{ok:true, dialog}` at once), the dismissal in navigate, history and tabs close (`dismissed_dialog`), `await_load` returning `loaded:false` with the dialog, `browser_dialog`, `browser_upload` (arm, click, wait 1.5 s, `DataTransfer` fallback, arm cleared by a drop guard) and `browser_screenshot`; the native-dialog sentence is appended to the `page_unresponsive` hint.
- Built, Linux engine: `engine_linux::attach` (script-dialog handler over `hold_script_dialog`, run-file-chooser handler over `on_file_chooser`, called from `BrowserAgentHooks::on_created`), the main-thread `thread_local` of `ScriptDialog` by id, `dialog_answer`, and `snapshot` (cairo `ImageSurface` copied to plain ARGB bytes on the main thread). `AppBrowserAgentHost` overrides `snapshot`, `dialog_answer`, `protected_roots` and `file_probe`, and its ticker also runs `expire_dialogs`. Non-Linux keeps `engine_stub.rs`.
- Phase-1 edits: `registry.rs` `begin_recreation` accepts a hidden `Dormant` tab that holds an agent lease (phase 1's `a_hidden_dormant_tab_is_not_recreated` still passes, it has no lease), new `saturated_by_protected()`; `layout_linux.rs` gains `on_main_thread`, which runs the task in place on the main thread (a synchronous Tauri command such as `browser_agent_stop` would otherwise wait on itself for the 10 s timeout), and `with_view` now uses it. `make_live_under` refuses with `browser_unavailable` when the cap is reached and nothing can be evicted. `clear_all` now resets the crash counters, the native-dialog marks, the held dialogs and the arms.
- Readings chosen: `dismisses_dialog(tool, args)` is true for navigate and history always and for tabs only with `close`; `plan_output(viewport device px, dpr, scroll_height CSS px, full_page, element)` with the element crop clamped to the snapshot in `render`, not in the plan, and `full_page` ignored when `ref` is given; `chooser_decision` takes the arm only when the permission is on; a prompt accepted without text answers with its default text (an empty string when it has none); an `Accept` on an alert is just a close; a held dialog in `browser_dialog status` and in results carries the message cut at 500 characters; the 60-second dismissal is `expire_dialogs` on the existing ticker (it wakes on `kick`, now also when a dialog is held, and stops when nothing is pending or held) rather than one task per dialog; the native-dialog window is 120 s because a native dialog has no close signal; the upload `click` goes through the runtime like `browser_click`, and the page's chooser is judged answered when the arm was consumed.
- WebKit contract applied: `confirm_set_confirmed` only on a confirm and a beforeunload dialog, `prompt_set_text` only on a prompt (any other call is a GLib critical), and the dialog is always closed.
- Walk-only (real engine): W3 an `alert`, `confirm`, `prompt` and `beforeunload` held and answered, the toolbar notice, the 60 s dismissal; a `prompt` dismissed returns null to the page (WebKit may return the default text instead; not measured); a chooser answered with `select_files` for one and for two files into a non-`multiple` input; the `DataTransfer` fallback; W2 screenshots of a hidden tab, with `ref`, with `full_page`, at scale factor 2, and that the Git panel stays on screen; Stop from the toolbar or `leader k` while a dialog is held (the stop paths now run `dialog_answer` on the main thread); `browser_screenshot` on a `FullDocument` snapshot of a very long page for memory.
- Checks: `cargo test` 4305 passed, 0 failed, 6 ignored (the kitty timing bounds); `cargo clippy --all-targets -- -D warnings` clean (only the existing `pulldown-cmark` manifest warning); `rtk proxy cargo fmt --check` clean; `pnpm exec tsc --noEmit` clean; `pnpm test` 289 files, 2596 tests passed; `cargo tree` shows one `cairo-rs` (0.18.5) and one `javascriptcore-rs`; the 35 locked files are unchanged by hash; `openspec validate browser-agent-tools` valid (only the existing long-requirement warnings); no real machine path in the diff.
- Gates (work-gates.sh 44703d22 browser-agent-tools) after this build: 6a, 6c, 6d PASS; 2 PASS (35 locked files unchanged); 5 WARN (cairo-rs 0.18.5 added, already in the lock through webkit2gtk; one version); 6b WARN 3 lines, all from earlier commits of the range (test-only fake host allows and the 7-argument test-only make_live), none added by this build; B5 REQUIRED is the existing review_fixes_r2_security_tests.rs from round 2, already reviewed.

## Fixes r2 (FRI-697)

- Console body: runs in the page's world, names `window.__nergalConsole` literally, receives `after`/`limit` as numbers and `level` as a string (`engine_args::prepare_main_world`), parses nothing. Tests: `review697r2.test.ts` (hijacked `JSON.parse`), `review_fixes_697_r2_tests.rs`.
- Errors of main-world bodies: caught and rethrown as a primitive `script error: ` string built by the recorder's `scriptError`, cut to 4 KiB; Rust cuts any engine message to 4 KiB.
- Lease: `LeaseBook::hold` returns whether it added; superseded calls release only what they added and close only a view they created.
- `browser_type` on whole-value inputs returns `not_actionable` when the field refused the value.
- Docs: design D8 wording and Revision 4, risk "agent code closes the wrapper early" accepted; spec scenario for error and console bounds, recorder name is the constant.
- Locked conflict: the per-tab recorder-name store in `shared.rs` stays (read only under `cfg(test)`) because the locked `hooks_tests.rs` and `inject_tests.rs` assert it.
- Walk-only: the exact text WebKitGTK gives for a thrown primitive string (assumed to start with the thrown text).
- Ruling r2 (orchestrator): adversarial r2 Nit 3 is closed by the runner no longer reading the per-tab recorder-name store (the page check is the only signal). The store itself stays because locked inject_tests.rs and hooks_tests.rs assert it is set and cleared; removing it would only churn locked tests for a write-only map.

## Fixes r1 (FRI-698)

- Dialogs: `browser_dialog` accept and dismiss go through `begin`, so a chained dialog is held; the slot is re-checked after `ready` and before every engine call, returning `dialog_open` without starting the call. A `DialogSink` (attached by the app host) dismisses every held dialog on `clear_all` and forgets the one of a crashed or closed tab; `expire_dialogs` also sweeps the dialog of a tab the user closed; `dialog_answer` no longer needs the tab label; the stored message and default text are cut to 500 characters.
- Uploads: each validated path is read once through `FileProbe::read_bounded` (`openat2` with `RESOLVE_NO_SYMLINKS`, `fstat` on the descriptor, `take(limit + 1)`); the chooser is answered with a private copy (`PrivateCopies`, cache folder, 0700/0600, original basename), removed through `release_holds` (Stop, toggle off, prune, session close) and at app start, and the folder is a protected root; the fallback sends the same bytes. A non-UTF-8 canonical path is `invalid_args`. An input without `multiple` is answered with one file and `attached` is that count.
- Screenshot: `plan_output_sized` bounds a full-page capture by area (48 Mpx) with `scrollWidth`; `check_surface_area` (64 Mpx) refuses before `copy_surface` allocates; `render` converts only the crop; a screenshot timeout compares the crash counter read before the snapshot.
- `on_script_dialog` is `cfg(test)`; docs: design D10, D14, Revision 5 and the spec scenarios.
- Red evidence: the three runner behaviors (chained dialog, dialog held during preparation, crash during the snapshot timeout) were confirmed failing by reverting their lines with the new tests in place; the rest compile only against the new API.
- Locked conflicts (not edited): `engine_tools_tests.rs` `a_chooser_is_answered_with_the_validated_paths` asserts exactly one engine call, so the chooser path cannot read `input.files.length` from the page (the count comes from the handler instead); `engine_stub_tests.rs` `the_signal_handlers_decide_through_the_pure_functions` still tests only the pure functions (rename or reword it).
- Rulings r1 (FRI-698, orchestrator): `attached` on the chooser path comes from the chooser handler (one file for an input without `multiple`), not a second page read, because locked `engine_tools_tests.rs` pins one engine call; the fallback path reads `input.files.length`. `on_script_dialog` stays `cfg(test)` (locked tests call it). Locked `engine_stub_tests.rs` test renamed to `the_pure_decision_functions_behave_as_the_handlers_expect` and re-locked; the real handlers are covered by `review_fixes_698_r1_tests.rs`.

## Fixes r3 (FRI-697)

- Important 1: the `bound` fallback in `console.js` is the constant `TRUNCATED` string, so a page `Object.prototype.toJSON` cannot inflate it. Test: `review697r3.test.ts` (toJSON replaced, output under 1 MiB).
- Important 2: measured on the real engine (WebKitGTK 2.50.4, main world): a page that replaces `Promise.prototype.then` changes and inflates the completion value and the rejection message of `call_async_javascript_function` (5,000,000 characters reached Rust in every case, a thenable too); the isolated world and a synchronous `evaluate_javascript` primitive are untouched. Result and source of the probe stay outside the repo. Fix: `console` is one synchronous `evaluate_javascript` (`calls::main_world_script`, `engine_linux::call`); `browser_evaluate` stores its capped value or error in the recorder under a per-call id (`keep`/`fail`), ignores the async call's value (`ignore_value`), and reads the outcome with a synchronous `take` (`calls::take_script`, `settle_evaluation`). A reply over 4 MiB is refused (`bound_reply`). The console level is whitelisted before it becomes a script literal. Design D3, D8 and Revision 6 updated.
- Nit 1: `browser_type` on a whole-value input refuses only when a non-empty write leaves the field empty (`runtime.js`), so a normalized `datetime-local` or `time` is accepted. Tests in `review697r3.test.ts`.
- Nit 2: the tail of the placeholder branch of `make_live_under` is `settle_new_view`; `review_fixes_697_r3_tests.rs` drives two generations on the shared rig (a superseded call that added no lease leaves the view and the lease; one that added it gives both back). Mutation check: closing unconditionally fails the first test.
- Reworded old tests whose subject changed shape: `review_fixes_697_r1_tests.rs` (evaluate script), `review_fixes_697_r2_tests.rs` (error builder), `review697r2.test.ts` (helpers read the outcome through `take`). No locked file edited.
- Residual (recorded in D8): the page can still make WebKit transfer a large completion value for the async evaluate call; Rust drops it unread, which bounds retention, not the transfer.
- Walk-only: patch `Promise.prototype.then` in a page and call `browser_console` and `browser_evaluate`; both must return normally.

## Fixes r2 (FRI-698)

- Copies: kept through Stop and permission off (WebKit reads the path at submit), removed on session close and at app start; per-session budget of 1 GiB (`invalid_args` naming the limit); a write that ends after its session was cleared deletes what it wrote (epoch check in `PrivateCopies`).
- Pseudo files: `/proc`, `/sys`, `/dev` are refused roots of the upload, and `fstatfs` on the open descriptor refuses proc, sysfs, devpts, debugfs, tracefs, securityfs, cgroup and cgroup2 with `path_not_allowed`. The ENOSYS fallback and the non-Linux unix open walk the path with `openat(O_NOFOLLOW | O_DIRECTORY)`.
- `browser_wait`: every branch returns `{ok:true, dialog}` when a dialog is held, including during the pause between polls.
- Screenshot hint names the cut side (`wider`/`taller`); `on_file_chooser` is `cfg(test)`.
- Accepted: WebKit allocates the full surface before `check_surface_area` (design Risks; walk-only).
- Red evidence: the new tests were run first against stubs with the old behavior and failed (12 of 18), then passed.
- The r1 test `stop_and_session_close_clear_the_copies_of_that_session` asserted the removed behavior and was replaced by `review_fixes_698_r2_tests.rs`. No locked file edited.
- User decision (2026-12-16, FRI-697 residual): accepted. A hostile page can still make WebKit transfer an inflated completion value of the main-world `browser_evaluate` call to the UI process before Nergal drops it unread (probe: probe-697-then-result in the work folder, outside the repo). Recorded in design D8 Risks; walk row: patch `Promise.prototype.then` on a page, `browser_console` and `browser_evaluate` still return normally.
- Verify r2 nit (FRI-698): upload copies are no longer orphaned when the session closes mid-read. `browser_upload` reads the session epoch before `spawn_blocking` and passes it to `UploadStore::stage_at`; the store refuses a stale epoch before writing and deletes what it wrote if the epoch changes afterwards. Test: `a_session_cleared_while_its_files_were_being_read_leaves_no_copy_behind` (red seen, then green).

Batch security fixes (SEC6): the browser permission is revoked when the session's agent PTY ends (`browser_agent::commands::agent_exited`, called from the `pty.rs` EOF path); delta spec requirement "The permission ends with the agent process"; details in the evidence of agent-control-integrations.

Batch security verify fixes (VER7): the permission is also revoked on a top-level `SessionEnd` (not `clear`/`resume`) of a session with a live PTY (`hooks::server::revoke_browser_on_session_end`), because the agent usually ends inside a shell that stays alive; details in the evidence of agent-control-integrations.

Walk fix (design Revision 8, tasks group 10, user decision 2026-12-17): the first tab an agent opens in a session without tabs shows the Browser panel (active session: `openPanel("browser", {focus: false})`; another session: its own panel view and collapse slots). Red 261e13d7 (2 of 3 failing before the build). vitest `src/lib/ctl` 214/0, tsc clean. Walk: in a session without browser tabs, with the Git panel open, ask the agent to open a localhost page; the Browser panel appears once, and a second navigation leaves whatever panel the user picked in between.

Ruling: walk nit, grant sentence twice (2026-12-17). The `browser.access-set` dialog showed the grant sentence as its reason and again as the `Grant` block. `precheck_tests.rs` (`force_destructive`) and `browser_access_tests.rs` (`why`) now expect the short reason `It gives this agent control of the browser pages of this session; the Grant line says what that covers.`; the `Grant` block assertions are unchanged. Delta spec updated. Re-locked both (precheck_tests.rs also in agent-control-git-files).

## Verify fix, Red (2026-12-19, design Revision 9, task 11.1)

Findings VER1-1, VER1-2. Red: "First agent tab of another session that shows a document tab" in `browserFirstOpen.test.ts` fails with `expected 'plan-md' to be null`.

## Verify fix, Build (2026-12-19, design Revision 9, task 11.2)

Builder (sonnet). The non-active branch of `showBrowserPanel` (`src/lib/ctl/browserHandlers.ts`) also sets `tabStateMapAtom[sid].activeTabId` to null, keeping the tabs, with the same default state shape as `openPanel`.

Checks: clippy `--all-targets -D warnings` clean (known `pulldown-cmark` warning only); `cargo test --lib` 4815 passed / 0 failed / 6 ignored; `cargo test --test '*'` and `cargo test --doc` pass; `rtk proxy cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm vitest run` 300 files, 2644 passed; `openspec validate` valid for the four agent-control and browser changes. Comment audit: every added comment states a WHY; no machine paths in the diff.

Gates (`work-gates.sh 42ecd6e0 browser-agent-tools`):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | WARN | 1 line(s) naming ~/.config or ~/.ssh: describe the location instead, or justify in evidence.md |
| B5. Security reviewer | REQUIRED | paths: src-tauri/src/ctl/commands/session.rs src-tauri/src/ctl/security_round3_tests.rs src-tauri/src/ctl/sessions_layout_support.rs src-tauri/src/mcp/worktree_sessions.rs src-tauri/src/mcp/worktree_sessions_build_tests.rs  — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 36 locked file(s) unchanged |

Gate 6d WARN is the `AGENTS.md` line brought by the merge of main (5bf8dc72): it names the product's own config directory, not an operator credential path. Accepted. B5 security review: covered by the short verify of this round (security in scope).

## Frontend review and walk fixes (2026-12-21)

Red f2d733c6 (failed by assertion first), build on top. Checks: tsc clean; pnpm test 300 files, 2659 passed; cargo clippy --all-targets -D warnings clean (known pulldown-cmark manifest warning only); cargo test --lib 4830 passed, 0 failed, 6 ignored; --test and --doc ok; rtk proxy cargo fmt --check clean; openspec validate valid. `work gates f2d733c6 browser-agent-tools`: 6a, 6b, 6c, 6d PASS; 2 PASS (locks unchanged).
