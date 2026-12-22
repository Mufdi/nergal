# Evidence: browser-child-webview

## Gate 1.2 (2026-12-15): PASS

Run on a debug build of branch HEAD `0d3d81c0` plus a throwaway probe, never committed. Setup: tauri `unstable` and `gtk = "0.18"` (`Cargo.lock` kept tauri 2.11.1), Vite on port 1420, the binary launched with an isolated scratch HOME and XDG dirs so no real user state was touched. X11, WebKitGTK 2.50.

- (a) Wrap in `setup`: the host webview's parent is a `GtkBox` inside the config-created `GtkApplicationWindow`. Removed from the box, put in a `gtk::Overlay`, and the overlay packed back with expand and fill. The app renders normally.
- (b) `Window::add_child` from `app.get_window("main")` inside one `run_on_main_thread` closure, `focused(false)`, remote `https://example.com/`: returns in 2-4 ms and the page load finishes in about 225 ms. After `add_child` the child's parent is the `GtkBox`; reparented into a `gtk::Fixed` overlay child (`set_overlay_pass_through`) at 500,120 600x450 it renders at that rect over the host. The host keeps keyboard focus right after `add_child`, after placement and 4 s later; real keys (xdotool) reach the host key-press handler, never the child.
- (c) Edge resize: under `unstable` without a handler, dragging the right edge by 200 px leaves the width unchanged (loss confirmed, design D12). Control: the installed release build without `unstable` resizes. With a host `button-press-event` handler (x within 8 px of the right edge, `toplevel()` downcast to `gtk::Window`, `begin_resize_drag(East, ...)`, propagation stopped) the resize works again.
- `with_webview` plus `recv_timeout` from the main thread runs inline and does not deadlock.
- The `WebviewWindow::as_ref().window()` fallback was not needed.

## Red (FRI-693, 2026-12-15)

Counts of `cargo test --no-fail-fast` in `src-tauri`, lib target: before, 3775 passed, 0 failed, 6 ignored (derived: the run after the change holds 3776 passed, and the only new test that passes is the documentation test below); the `main.rs`, `agent_foundation_cost` and `agent_foundation_migration` targets pass 1 each, before and after. After: 3776 passed, 105 failed, 6 ignored. All 106 new tests live in `browser_webview::*`, `capabilities_tests` and `main_window_lookup_tests`; 105 fail on an assertion or a `not implemented` error, none fails in a pre-existing test. The one new test that passes is `capabilities_tests::runtime::app_command_from_a_local_origin_shows_the_hole_the_navigation_filter_closes`: it documents behaviour that holds today (no app ACL manifest), so it is not a Red. `cargo clippy --all-targets -- -D warnings` and `rtk proxy cargo fmt --check` pass. The `browser_webview` module carries `#![allow(dead_code)]` until the commands are registered (4.6).

Task 1.1: `cargo check` and `cargo test --no-run` pass; `Cargo.lock` keeps tauri 2.11.1 and only gains `gtk` under the `nergal` package. Under `unstable` the dev window loses edge resizing until task 4.7 (design D12).

Task 3.2 kept: the mock runtime carries the ACL of the real context (`tauri::generate_context!()`), so a child `browser-bt-1` added inside window `main` is allowed `plugin:app|version` today and the test fails; walk row W6 stays conditional on dropping it.

- 2.1 `bounds_tests`: `rectangle_is_clamped_to_the_window`, `collapsed_slot_hides_the_child`
- 2.2 `profile_tests`: `profile_directory_per_workspace`, `path_traversal_in_a_workspace_id_is_refused`, `open_for_a_traversal_workspace_fails_without_creating_a_directory`, `workspace_comes_from_the_session`, `open_uses_the_workspace_of_the_session_for_the_profile`, `profile_data_dir_matches_the_confinement_data_dir`, `missing_data_directory_fails_the_open`
- 2.3 `profile_confine_tests`: `profile_root_is_a_protected_path`, `file_tools_refuse_a_profile_file`
- 2.4 `policy_tests`: `subframe_documents_still_load`, `page_initiated_navigation_to_a_blocked_scheme`, `child_cannot_navigate_to_the_app_origin`, `packaged_build_allows_port_1420`, `navigation_policy_carries_the_mode_into_the_host`, `labels_are_built_from_safe_tab_ids_only`
- 2.5 `registry_tests`: `closing_a_tab_closes_its_webview`, `closing_a_session_closes_all_its_webviews`, `older_state_is_ignored`, `rectangle_and_visibility_arrive_together`, `navigate_is_not_filtered`, `navigate_while_pending`, `hide_requested_while_the_child_is_being_created`, `close_while_pending_leaves_no_orphan`, `close_all_against_an_open_in_progress`, `set_state_before_open_arrives`, `an_open_with_a_newer_state_than_the_placeholder_wins`, `open_twice`, `frontend_reload_leaves_no_orphans`, `navigation_updates_the_tracked_url_and_a_crash_page_never_replaces_it`, `dormant_recreation_reads_the_current_url`, `a_hidden_dormant_tab_is_not_recreated`, `live_webview_cap`, `a_visible_entry_is_never_the_eviction_candidate`, `focus_is_written_only_through_the_focus_module`
- 2.6 `crash_budget_tests`: `crash_loop_is_bounded`, `crash_budget_resets_after_sixty_seconds`, `crash_page_url_passes_the_navigation_filter`
- 2.7 `key_filter_tests`: `code_table_maps_the_keys_nergal_intercepts`, `palette_shortcut_from_inside_the_page`, `alt_arrow_moves_zone_focus_and_never_reaches_the_page`, `page_editing_and_rich_text_chords_reach_the_page`, `keys_outside_the_set_reach_the_page`, `browser_chords_map_to_browser_actions`
- 2.8 `focus_tests`: `closing_an_overlay_restores_page_focus_only_if_it_had_it`, `a_child_focus_out_during_the_hide_is_ignored`, `typing_after_a_browser_action_stays_in_the_page`, `intercepted_move_chords_hand_focus_to_the_host_and_drop_the_memory`, `stale_page_focus_does_not_leak_to_a_later_overlay`, `a_leader_action_that_moves_focus_elsewhere_is_not_undone`, `leader_continuation_after_the_hint_appears`, `a_hide_that_is_not_an_overlay_clears_the_memory`, `a_child_focus_out_outside_a_hide_moves_focus_to_the_host`, `ctrl_l_then_an_overlay_open_and_close_does_not_restore_the_page`
- 2.9 `registry_phase2_tests`: `commit_and_url_sequences_move_independently`, `an_unchanged_url_leaves_the_url_sequence`, `a_crash_page_leaves_the_url_sequence_alone`, `load_state_reads_the_four_counters_from_one_lock`, `sequences_survive_dormant_recreation`, `a_closed_tab_no_longer_exists`, `a_leased_entry_is_never_evicted`, `all_entries_protected_lets_the_open_proceed`; `visibility_tests`: `effective_visibility_follows_desired_state_and_leases`, `parking_and_unparking_produce_no_focus_event`, `hiding_and_showing_still_feed_the_focus_machine`
- 3.1 `capabilities_tests`: `capabilities_grant_nothing_to_browser_labels`
- 3.2 `capabilities_tests::runtime`: `plugin_command_from_a_browser_label_is_denied_even_with_a_local_origin` (red), `app_command_from_a_local_origin_shows_the_hole_the_navigation_filter_closes` (documentation, passes)
- 3.3 `main_window_lookup_tests`: `source_scan` (fails at `commands/config_misc.rs:69`, `notify.rs:106`, `lib.rs:498` and `lib.rs:862`; task anchors refreshed to these lines)
- 4.1 `commands_tests`: `open_rejects_a_file_url_without_calling_the_host`, `open_inserts_a_pending_entry_first_then_creates_one_unfocused_webview`, `creating_a_child_keeps_focus_in_the_host`, `the_create_spec_carries_a_navigation_policy_that_refuses_the_app_origin`, `hide_requested_while_the_child_is_being_created`, `close_while_pending_leaves_no_orphan`, `close_all_against_an_open_in_progress`, `navigate_while_pending_changes_the_loaded_url`, `navigate_is_not_filtered_by_the_state_sequence`, `set_state_before_open_arrives`, `open_twice`, `every_host_call_runs_with_the_registry_lock_free`, `back_and_forward_navigate_history`, `reload_current_page`, `crash_reload_loads_the_url_the_page_had`, `crash_loop_is_bounded_and_reload_leaves_the_crash_page`, `showing_a_dormant_tab_recreates_it_at_the_url_the_page_had`, `closing_a_session_closes_all_its_webviews`, `close_all_closes_every_webview`, `closing_a_tab_closes_its_webview`, `download_is_refused`, `events_go_to_the_main_webview_only`
- 4.2 `page_event_tests`: `single_page_navigation_updates_the_url_bar_and_history`, `title_updates_the_tab_label`, `events_carry_the_tab_id_of_the_emitting_webview`
- 4.3 `coverage_tests`: `every_webview_command_has_one_not_agent_facing_ledger_row`, `every_webview_command_is_registered_in_generate_handler`
- 4.4 `create_tests`: `open_and_dormant_recreation_share_one_path`, `all_entries_protected_lets_the_open_proceed`, `a_parked_child_is_placed_off_screen_and_sends_no_focus_event`, `window_state`, `the_host_commit_callback_bumps_the_commit_sequence`; `hooks_tests`: `a_handled_new_window_emits_no_event`, `an_unhandled_new_window_opens_a_nergal_tab`, `hooks_never_hold_the_registry_lock`, `close_all_notifies_after_the_drain`

Stub seams the Green phase fills, all in `src-tauri/src/browser_webview/`: `commands.rs` holds the testable core (`BrowserEnv`, `open_tab`, `set_state`, `navigate_tab`, `history_action`, `close_tab`, `close_session`, `close_all`, `handle_crash`) that the 13 `#[tauri::command]` wrappers of task 4.5 call; `host.rs` holds `ChildHost`, `ChildEvents`, `EventEmitter`, `CreateSpec`, `PageEvent` and its two pure builders; `create.rs` holds `create_child`, `apply_current` and `ChildEventSink`; `fake_host.rs` (test-only) holds the fake host, hooks and emitter that record calls and count registry-lock violations. `ChildHost::apply` takes the `Visibility` and the raw rectangle, so `normalize` runs in the layout module with the window size.

## Build (FRI-693, 2026-12-15)

Tasks 2.10, 3.4, 4.5 and 4.6 done. Task 4.7 (`layout_linux.rs`) and groups 5-6 stay open for FRI-694 and FRI-695.

Counts of `cargo test --no-fail-fast` in `src-tauri`, lib target: 3881 passed, 0 failed, 6 ignored (Red left 3776 passed and 105 failed; the 105 now pass, and the documentation test of 3.2 keeps passing). The `main.rs`, `agent_foundation_cost` and `agent_foundation_migration` targets pass 1 each. `cargo clippy --all-targets -- -D warnings`, `rtk proxy cargo fmt --check` and `pnpm exec tsc --noEmit` are clean. No locked test file was edited.

Deviations from `implementation.md`:
- `layout_stub.rs` is compiled on every target, Linux included, instead of only `cfg(not(target_os = "linux"))`: Linux wires the same unsupported host until FRI-694 adds `layout_linux.rs`, so `browser_webview_supported` is false everywhere and the panel keeps the iframe. FRI-694 gates it and swaps the host in `env_from` (`commands.rs`). No `gtk` wrap was added in `setup`.
- The module-level `#![allow(dead_code)]` is gone. What remains is narrow: whole-file allows in `bounds.rs` and `crash_budget.rs` (only the GTK host calls them) and item-level allows, each with a WHY comment, on items the GTK host or phase 2 (FRI-691) will call. `fake_host` carries an allow because it records a field no test asserts.
- Registry additions beyond the listed methods, needed by the commands: `begin_close` (one lock decides whether a close waits for creation, closes a live webview or only drops the entry), `begin_apply` (reads the desired state and records the applied visibility with the focus transition under one lock), `set_overlay_hint`, `clear_crashed`, `set_chords` and `decide_chord`. `set_url` also moves the tracked URL, and `url`/`current_url` return the URL to load (tracked URL, else the open URL).
- `browser_webview_set_key_intercepts` takes `chords: [{ctrl, shift, alt, meta, code, kind}]` with `kind` in `overlay | move | action`; codes outside the key table of `key_filter.rs` are dropped. `browser_webview_history` takes `action` in `back | forward | reload | hard_reload`. `browser_webview_open` takes `state: {rect, visible}`.
- The managed state is `Arc<BrowserWebviewRegistry>` and `Arc<dyn ChildHooks>` (holding `NoHooks`), next to `worktree_gate`.
- Dormant recreation resolves the profile directory from `dirs::data_dir()` at recreate time, because `set_state` has no data directory argument.

Gate 6b (34 suppression lines, all `allow(dead_code)`): each marks an item that only the GTK host of task 4.7 (FRI-694) or the phase-2 agent tools (FRI-691) will call, or a registry method that only tests call because production uses a combined method. They carry no `unwrap`, `ignore` or lint bypass, and FRI-694 removes the first group when `layout_linux.rs` lands. Gates 6a, 6c, 6d and 2 (18 locked files unchanged) pass; 5 and B5 are skipped by the script.

## Build (FRI-694, 2026-12-15)

Task 4.7 done as revised, plus the guard test 4.8. `layout_linux.rs` is the real `ChildHost` on Linux; `layout_stub.rs` compiles only on `cfg(not(target_os = "linux"))`, `env_from` builds a `GtkHost` on Linux and `browser_webview_supported` is true there. `wrap_host_once` is called from `setup` next to the BUG-01 handler (`lib.rs`).

Architecture decision (user, 2026-12-15, after a confirmed security finding): pages are NOT tauri webviews. A webview created with `add_child` gets tauri's IPC injected, and `plugin:__TAURI_CHANNEL__|fetch` skips the ACL against a global queue with sequential ids, so a hostile page could read terminal frames. Each page is a raw `webkit2gtk::WebView` (webkit2gtk 2.0.2, wry's version) built by `layout_linux.rs` and put in its own `gtk::Fixed` inside the `gtk::Overlay` around the host. No tauri label exists for a page; the registry label is only our own key. Mapping of the tauri builder features to WebKit:
- data directory -> one `WebContext` per profile directory (cached), built on a `WebsiteDataManager` whose base data and cache directories are the profile directory, with persistent text cookie storage as wry does; `download-started` is connected once when the context is created, cancels the download and routes it by `download.web_view()`.
- `on_navigation` -> `decide-policy`: `NavigationAction` for every frame is allowed only when `NavPolicy::allows` says so; `NewWindowAction` goes to `ChildEvents::on_new_window` and is ignored.
- `on_new_window` -> the `create` signal routes to the same hook and returns `None`.
- `on_page_load` -> `load-changed` (`Started` and `Finished` emit page events, `Committed` calls `on_commit`).
- `focused(false)` -> the view never grabs focus unless `CreateSpec::focused`.
- history, reload, navigate, focus -> direct calls on the widget the host keeps per child.

Consequences: tauri's `unstable` feature is removed from `[dependencies]` (production `cargo check` and `clippy` pass without it) and added to `[dev-dependencies]` next to `test`: it was needed, because locked `capabilities_tests::runtime` (3.2) builds `WebviewBuilder` and `WindowBuilder` and calls `get_window`, all behind `unstable`. `Cargo.lock` is unchanged (tauri stays 2.11.1). Without `unstable` the undecorated window keeps tauri's own edge resize, so our edge-resize handler is gone; the host keeps one `button-press-event` handler that only sends `FocusEvent::HostClick`. The `get_window("main")` and `get_webview("main")` sites that FRI-693 migrated for the child-in-`main` design are back to `get_webview_window("main")` (`lib.rs`, `notify.rs`, `commands/config_misc.rs`), because `get_window` needs `unstable`. That would fail locked test 3.3, so by the orchestrator ruling `src-tauri/src/main_window_lookup_tests.rs` and its `mod` line in `lib.rs` are deleted (the only locked-file change; the re-lock is the orchestrator's).

Task 4.8: `no_tauri_ipc_tests::a_page_gets_no_tauri_ipc` walks the production `.rs` files of `browser_webview/` (skips `*_tests.rs` and `fake_host.rs`) and fails on `add_child`, `WebviewBuilder` or `WebviewWindowBuilder`. It was written first and failed against the previous `add_child` implementation (it named both words in `layout_linux.rs`), then went green with the raw WebKit rewrite.

Counts of `cargo test --no-fail-fast` in `src-tauri`, lib target: 3882 passed, 0 failed, 6 ignored; the `main.rs`, `agent_foundation_cost` and `agent_foundation_migration` targets pass 1 each. `cargo clippy --all-targets -- -D warnings` and `rtk proxy cargo fmt --check` are clean.

Other deviations from `implementation.md`: loading flags come from `load-changed`, not tauri's `on_page_load`, so each page event carries `can_back` and `can_forward` read in the same main-thread turn; crash recovery calls `handle_crash` through `env_from` (now `pub(super)`); the `allow(dead_code)` markers for FRI-694 are gone, a module-wide `cfg_attr(not(linux), allow(dead_code))` in `mod.rs` covers the stub targets, and item-level allows with a WHY remain on `FocusEvent::UrlBarFocus`, `CreateSpec::session_id`, `BrowserAction`, `browser_chord_action` and `policy::tab_for_label`.

Only a live walk can verify: real key interception and the focus hand-off to the host, mouse and scroll input reaching a page through the pass-through overlay, tauri's own edge resize still working on the undecorated window, placement while resizing and docking, cookies and logins persisting per workspace profile, `window.open` and `target=_blank` opening a Nergal tab, navigation to the app origin refused, the crash page after three crashes, download refusal, and `Parked` rendering.

## Locked-test ruling (orchestrator, 2026-12-15): task 3.3 retired

Locked test `main_window_lookup_tests::source_scan` (task 3.3) forbade `get_webview_window("main")`. Revision 2 removes Tauri child webviews, so window `main` keeps one webview and that call keeps working. `Manager::get_window` and `get_webview` need the `unstable` feature (`tauri-2.11.1/src/lib.rs:541,562`), which production drops. The ruling deletes `src-tauri/src/main_window_lookup_tests.rs` and its `mod` line, and the call sites return to `get_webview_window("main")`. The requirement "Main window lookups survive child webviews" leaves the delta spec. `.red-tests` drops the entry; the other 17 locks are unchanged.

## Review round 1 fixes

Fixes for adversarial Important 1-7, Nits 1-5 and the security Nit 1 (security Important 1 was already closed by Revision 2). New tests: `review_fixes_tests.rs` (14 behavioural, failing on the previous code) and `review_fixes_api_tests.rs`. No locked file changed.

- Creation identity: each entry carries a `generation`; `finish_creation_for` and `fail_creation` act only on the generation that started the creation. A per-tab creation gate serializes create, finish and close of one label, so a superseded creation closes only its own view and its successor creates afterwards. A per-tab apply gate makes every host apply re-read the newest desired state.
- Eviction: `claim_eviction` rechecks and marks the victim under one lock; a failed victim close restores it. Every `create_child` error leaves no stranded `Pending` entry and no live child the frontend thinks failed; a failed recreation returns to `Dormant` with URL and sequences.
- `set_url` on a live entry only records the request; the tracked URL and `url_seq` move when the engine reports (or immediately for `Pending` and `Dormant`, once). `navigate_tab` and `recreate` check `allow_navigation`. Only the generated crash page is masked in page events (exact equality).
- Final argument shapes: `browser_webview_open(session_id, tab_id, url, rect, visible, seq) -> "created" | "already_exists" | "superseded"` (flat like `set_state`, no nested `state`); `browser_webview_set_key_intercepts` chords take `meta` optionally and the command returns an error naming key codes outside the table while still applying the others; the table now includes Home, PageUp, End and PageDown.
- `close_session` also drops every placeholder (they carry no session).

Counts: `cargo test` lib 3900 passed, 0 failed, 6 ignored; `cargo clippy --all-targets -- -D warnings` and `rtk proxy cargo fmt --check` clean. Gate 6b lists 10 new `allow` lines: eight `allow(dead_code)` on registry methods only tests call (each with a WHY comment) and one `allow(clippy::too_many_arguments)` on the open command, whose arguments follow the flat `set_state` shape.

## Red (FRI-695, 2026-12-15)

Tasks 5.1-5.8 written as failing vitest tests with signature-only stubs. `pnpm test`: before 2372 passed in 260 files; after 2372 passed and 52 failed in 10 new files, all new, each on `not implemented` or an assertion. `pnpm exec tsc --noEmit` is clean. The 10 test files are locked in `.red-tests`.

Signature choices the build must follow: `blockingOverlays(candidates, slot)` takes pure `{selector, rect, insideSlot, floatingPanelId}` records because vitest runs in node without a DOM; `nextChildSeq(tabId)` with `resetChildSeq()`; `toasterPosition(visibleChildren: number)`; `visiblePorts(ports, appPort)`; `browserPageEventAction` takes `{sessionId, event}`; `buildIntercepts(registry, overrides)` returns `{ctrl, shift, alt, meta?, code, kind}[]`; `replayTarget()` lives in `keyIntercepts.ts`.

## Build (FRI-695, 2026-12-15)

Task 5.9 and group 6 (6.1-6.5) done. Counts: `pnpm test` before 2372 passed + 52 red, after 2424 passed in 270 files, 0 failed; `pnpm exec tsc --noEmit` clean. No locked file changed, `src-tauri/` untouched, cargo not run.

Files: `src/lib/dom.ts`, `src/lib/browser/{childState,overlayBlock,renderBackend,childSeq,toasterPosition,keyIntercepts,portsList}.ts`, new `src/lib/browser/releaseFocus.ts`, `browserPageEventAction` and the new atoms and actions in `src/stores/browser.ts`, `BrowserIframeView.tsx`, `WebviewSlot.tsx`, `BrowserPanel.tsx`, `BrowserHost.tsx`, `BrowserToolbar.tsx`, new `useBrowserChildViews.ts` (the sync loop, overlay scan, key intercept push and event handlers), the `elementOf` guards in `useKeyboardShortcuts.ts`, the `data-nergal-overlay` markers and tooltip sides, `Workspace.tsx` toaster position, and docs `architecture.md`, `patterns.md` (§1.2 note, new §16), `shortcuts.md`.

Deviations and choices:
- `useBrowserChildViews.ts` holds the host logic instead of growing `BrowserHost.tsx`; `BrowserHost` calls it with its `visible` flag.
- `data-nergal-overlay` on `FloatingPanel` sits on the card, not on the `fixed inset-0` wrapper (the wrapper would always cover the slot). The which-key marker is on the inner card for the same reason, the quake root carries it only while its slide phase is not `hidden`, and the editors dropdown and `TabBar` overflow markers are on the menu, not on the transparent click-away scrim.
- `browserCloseTabAction` closes the backend view for any tab whose render is not `iframe` (not only `webview`), so a tab closed while its open is in flight is still closed (the backend treats an unknown or pending tab as a no-op or `AfterCreation`).
- `WebviewSlot` is rendered only for the active tab, so the slot query finds exactly one element.
- Effective render is `effectiveRender(tab.render, supported)`; `render: "webview"` is written only after `browser_webview_open` succeeds, and store actions (navigate, history, close) branch on that stored value.
- New store atoms: `browserWebviewSupportedAtom`, `browserChildVisibleAtom`, `browserNoticeAtom`, `browserAppPortAtom`, plus `browserSetRenderAction` and `browserMarkIframeFallbackAction`.
- `buildIntercepts` gets the resolved registry and the overrides without locked ids, because the resolved registry already holds the rebound keys.
- The key intercept kinds: leader and palette `overlay`; `Ctrl+L`, the four zone-focus chords, quake, shell pane and every `Ctrl+Shift+{key}` `move`; `Ctrl+1..9` and the tab family `action`. Task text and tests fix these; any other kind choice is untested.

Only the walk can verify: the real page rectangle under dock and floating modes and while resizing, overlay hiding and restoring for palette, which-key, ports menu, floating panels, quake and fullscreen terminal, `Ctrl+K`, leader and `Ctrl+L` from inside a page, browser chords from a page and the focus move after `Ctrl+Tab`, the `Ctrl+Shift+R` hard reload, `Alt+Arrow` zone moves from a page, the URL bar focus hand-off, toasts landing bottom-left beside the dock, the fallback notice and the blocked-download notice, `window.open` opening a tab, session switch keeping page state, and the iframe fallback on a non-Linux target.

Security nit (frontend side, added to the Build section): `useBrowserChildViews` subscribes to `focusZoneAtom` and calls `releaseBrowserPageFocus` (`browser_webview_release_focus` for the active webview tab) when `shouldReleasePageFocus(previous, next)` says the zone moved away from the browser panel zone (`src/lib/browser/focusRelease.ts`, test `focusRelease.test.ts`). Assumption for the walk: the page counts as zone `panel`; confirm that a floating browser and terminal clicks both flip `focusZoneAtom`, and that typing in the terminal after an overlay closes never reaches the page.

## Review round 2 fixes

- Important 1: `unstable` restored in `[dependencies]` tauri plus Nergal's own host edge-resize handler (`layout_linux.rs`, pure `edge_resize::edge_at`); guard test parses `Cargo.toml`.
- Important 2: spec, proposal, design (Revision 3) and implementation aligned; `openspec validate browser-child-webview` valid.
- Important 3: `ProfileCache` for per-profile `WebContext`; closing-widget and framing scenarios stay walk-only.
- Nits 1-5 fixed except `browser_chord_action`, kept because the locked `key_filter_tests.rs` calls it; `set_current_url` kept for the locked registry tests, production uses `adopt_page_url`.
- New tests in `src-tauri/src/browser_webview/review_fixes_r2_tests.rs`. clippy --all-targets -D warnings clean; cargo test 3913 passed, 0 failed, 6 ignored; fmt --check clean.
- Security round 2 nits: page events coalesced per tab (100 ms, last state wins) with titles cut to 512 chars; main frame refuses `data:`/`blob:` except the crash page (WebKit response policy); `browser-profiles/` and profile dirs created and tightened to 0700. Spec scenarios added, design updated, `openspec validate` valid. cargo test 3925 passed, 0 failed, 6 ignored; clippy and fmt clean.

## Walk fix round 2 (2026-12-21)

Red c5dd7585 (failed by assertion first; test-writer report: 16 failing across the four changes), build on top. Checks: tsc clean; pnpm test 307 files, 2705 passed; no Rust touched. Gates (base 67d163f7):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 32 locked file(s) unchanged |

Ruling (orchestrator): the locked `src/lib/browser/overlayBlock.test.ts` exempted the literal `"browser"`, the id the browser floating panel never used (it stores geometry as `"browser-v4"`), which is the D7 defect itself. The Builder kept both ids exempt to satisfy it; the orchestrator corrected the locked test to use `BROWSER_FLOATING_PANEL_ID`, removed the legacy `"browser"` exemption from `overlayBlock.ts` and re-locked the file (hash 0056e776). D7 root cause confirmed on the installed deb of 756b88ec: floating page blank wherever the window sits, dock paints.

Verify round 1 (same review as foundation round 3): VER1-2/VER1-4 fixed test-first (Red d0345beb `urlInputHosts.test.ts`), VER1-3 `docs/shortcuts.md` "Browser panel: Ctrl+Tab". Other ids belong to foundation and sessions-layout code (see foundation evidence). Gates (base ee38aec3) PASS.

## Walk fix round 3 (2026-12-21): Red
- Orchestrator ruling: locked `src-tauri/src/browser_webview/coverage_tests.rs` gains `browser_webview_hold_page_focus` in `COMMANDS` (13 -> 14) and nothing else; re-locked with the new Red file `dialog_focus_tests.rs`.
- Red: `a_confirmation_dialog_takes_the_keyboard_from_the_page_and_gives_it_back` FAIL (Ok(false) vs Ok(true)); both coverage tests FAIL (no ledger row); the URL bar and unknown-tab cases pass against the stub by construction (they assert nothing moves).
- Build: `BrowserWebviewRegistry::hold_page_focus` (one lock: Host -> false; Page/HostHoldingPage -> Intercept(Overlay)), `commands::hold_page_focus` (focus_host only when held), ledger row NotAgentFacing. Full check: cargo test 4836/0/6, clippy --all-targets clean (manifest warning unused pulldown-cmark is pre-existing, not from this diff), fmt clean, tsc clean, vitest 2737. Locks intact.
- Verify VW3 Red (orchestrator-written, VW3-1/VW3-4): `dialog_release_tests.rs` 3 FAIL (release from HostHoldingPage gives Page + one page focus; inactive window gives Page, no focus; hold from HostHoldingPage false), 1 pass by construction (host click then release keeps Host). Ruling: locked `coverage_tests.rs` gains `browser_webview_release_page_focus` (14 -> 15), re-locked.
- VW3 fixes: `FocusEvent::DialogClosed` (HostHoldingPage -> Page + RestoreFocus via run_focus, honors window_active), `release_page_focus` command + ledger row, hold true only from Page. Full check: cargo test 4840/0/6, clippy clean (pre-existing manifest warning), fmt clean, tsc clean, vitest 2738. Locks intact.

Close gates 2026-12-21 (HEAD 76ad82b6, after the batch-wide comment audit): `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing unused `pulldown-cmark` notice), `cargo test` 4840 passed / 0 failed / 6 ignored, `cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm test` 315 files, 2749 tests passed; `openspec validate` valid for all 12 batch changes. Comment audit over the whole batch diff: 44 WHAT comment lines removed in 25 files (76ad82b6, comment-only); 6 WHAT-leaning lines in locked test files kept (locks untouched). Path scan of the diff and change dirs: no real machine path (only placeholder paths such as `/home/u/proj` in deep-link scenarios and protected-root names in policy prose). Voseo sweep: 0 hits. Locks: 273/273 hashes match.

## Revision 7 re-check (task 10.3), deb14 at 8c85b6c8, 2026-12-21

- A real Codex session called `request_session_resume`; with the Browser panel showing its landing view (no page) the "Worktree request" card sat at the bottom-right.
- After opening a local page in the dock with the request still pending, the same card moved to the bottom-left at once and stayed fully visible; the page filled the dock slot. Worktree and resume requests render in the same card element, so one request kind covers both. Request denied afterwards with `nergal ctl worktree.deny`.

## Close-check decisions for task 9.4 rows (Revision 6)

- W7 palette clause: a control run on deb13 with no browser at all gave the same `focus_zone` `terminal` after `Ctrl+K` then `Esc`; dismissing the palette sends focus to the terminal on purpose (`CommandPalette.tsx`). The row now expects the terminal; the page did not take focus: PASS.
- W10: from the page, `Ctrl+Shift+0` toggled dock and floating with the page in the new slot; from the URL bar and the reload button it did nothing, as the replaced requirement states: PASS.
- W5 app-window reload: not applicable to the installed app. Reloading the app window exists only in the dev build (Vite reload); the installed deb has no reload path, so the row's dev clause cannot happen to a user. The other W5 clauses passed on deb13 (no notification while focused, second instance raises the window, SPA `pushState` followed by the URL bar).
- W7 cookie isolation across workspaces, by code reading: `commands.rs` resolves the tab's workspace (`workspace_for_session`) and its profile through `profile::profile_dir(data_dir, workspace_id)`; `layout_linux.rs` `context_for` keeps one `WebContext` per profile dir, and `build_context` stores cookies in `<profile_dir>/cookies`. Two tabs of one workspace share a context and its cookie jar (walked: PASS on deb13 with httpbingo.org); a tab of another workspace gets a different profile dir, so a different jar.
- W11 iframe fallback: not reachable by a user on Linux. `renderBackend.ts` `chooseRender` picks the iframe only when child webviews are unsupported or creating one failed; Linux always supports them, so no row can force the fallback on the installed app.
- W7 window edge and corner resize: PASS by the user with a real mouse (with a page in the dock and with none).
- W8 "Show all tabs" overflow over the page: not walked (needs enough right-panel tabs to overflow). Accepted by code: its menu (`TabBar.tsx`) carries the same `data-nergal-overlay` marker as the top bar editors dropdown (`TopBar.tsx`), which the walk passed (page hides while open), and `overlayBlock.ts` `OVERLAY_SELECTORS` lists that marker.
- Native page dialogs (Revision 8, Red 43eb5505, fix 2d24fc0d), re-check on deb15 by the user with a real mouse: alert Close, confirm Cancel (`confirm=false`), prompt field + OK (`prompt=hi`) in the dock and in floating mode, and a sidebar session click with the page shown: all PASS. Before the fix (deb14) the alert's Close ignored every click and only Enter closed it. Side observation: while a script dialog is open a window shrink shows black in the slot until it closes (the web process waits for the answer).
