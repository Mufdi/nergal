## Build

Commands run in the worktree (Green phase, Red tests untouched):

- `cargo clippy --all-targets -- -D warnings` (src-tauri): `0 errors, 1 warnings` (the warning is the pre-existing `unused dependency pulldown-cmark`).
- `cargo test` (src-tauri): `cargo test: 2600 passed, 6 ignored (5 suites, 83.93s)`, including `alerts_tests`, `session_alerts_tests`, `pty_alerts_tests` and `notify_args_tests`.
- `rtk proxy cargo fmt --check` (src-tauri): exit 0. Touched files formatted with `rustfmt --edition 2024 --config skip_children=true`.
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files  203 passed (203)`, `Tests  2091 passed (2091)`.

Deviations and notes:

- `onPrune` in `sessionScopedMapAtom` only receives the stored value (pinned by `sessionScope.test.ts`), and a bell value is a bare expiry number, so the bell timer cannot be found from it. Added `onSessionPruned(hook)` in `src/stores/sessionScope.ts`; `terminalAlerts.ts` uses it to cancel the owner timer.
- `reopenSessionState(key)` is called in `terminalService.ts` right after `entries.set(key, entry)` in the terminal-entry creation path.
- `NotificationKind` already contained `program` from the test-writer stub, so 5.2 needed no change.
- Manual, walk and screenshot tasks (6.4, 6.5, 8.3 to 8.11) are not done and stay unchecked.

## Gates (orchestrator, base 0f6d8c9f)
- work-gates.sh: 5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, Red locks PASS (9). B5 security REQUIRED by path match: covered by the batch security review (notify-send argv and body escaping are real boundaries).
- Full suite: vitest 203 files / 2091 tests, cargo 2600 passed / 6 ignored, clippy clean, fmt clean, tsc clean.
- Note: its two lines in src/components/terminal/terminalService.ts (import + reopenSessionState call) landed in the FRI-681 review-fix commit, which edited the same file.

## Review fixes

- Important 1 (progress routing): new `src/stores/terminalAlertsReview.test.ts`. Pre-fix the prune-release case failed (red: 2 failed, 3 passed in the file, the routing cases already held); green after `onSessionPruned` release in `terminalProgress.ts`. 4 routing cases now guard `termProgressAtomFor`, `rowProgressAtomFor` and `paneTerminalKey`.
- Important 2 (agent terminal BEL and progress): new `src-tauri/src/pty_alert_route_tests.rs`. Red: compile error (`alert_route`, `AlertRoute` missing). Green: `cargo test --lib alert` 55 passed after extracting `alert_route` and using it in `spawn_alert_pump`.
- Important 3 (Settings copy): label now "Agent waits or a program notifies" with help text; delta spec MODIFIES "Notification level setting" (copy only, no test per rule).
- Nit 1: locked tests pin `session_id` in both payloads, so the name stays; doc notes on `alert_payload` and `TerminalAlertPayload`.
- Nit 2: progress timers now cancel through `onSessionPruned` like bells (single mechanism); existing prune-timer tests in `terminalProgress.test.ts` stay green.
- Nit 3: bar rendered before the label pill in `TerminalPane.tsx` (pill paints above at equal z-index). Visual, covered by task 6.4 screenshot check.
- Nit 4: red `drops a toast whose owner session is closed` (a notification was sent); green after the `isSessionClosed` guard in `hooks.ts`.
- Nit 5: derived atom caches released on prune (test in Important 1 file).
- Gates: `pnpm test` 209 files / 2110 tests pass, `tsc --noEmit` clean, `cargo fmt --check` clean. Clippy `-D warnings` currently fails only on `build_terminal_session_with_config` never used (kitty agent work in `pty.rs`, not this change).


## Security review fixes
- Security nit 2 (impersonation): red `always prefixes the session name`, `strips hidden and bidi characters`, `falls back to Terminal` (`programNotificationTitle.test.ts`) and `sanitize_drops_hidden_format_characters` (U+202E and others survived); green after the prefix helper and `is_hidden_format`.
- Security nit 4 (OSC 99 growth): red `unfinished_osc_99_chunks_are_capped_while_accumulating` and `control_characters_in_a_chunk_do_not_eat_the_visible_budget` (the held buffer grew to 25 000+ characters); green after `append_capped` sanitizes and cuts each chunk.
- Locked-file ruling needed: the two edited assertions in `src/stores/terminalAlertsListener.test.ts` change that file hash in `handoff/.red-tests`.

## Lock ruling (orchestrator, security review)
- Two assertions in the locked `src/stores/terminalAlertsListener.test.ts` pinned "program title wins", which the security review replaced with "session name prefixes the program title" (anti-impersonation). The spec delta changed accordingly; the edit is accepted and the file re-locked.

Close gates 2026-12-21 (HEAD 76ad82b6): batch-wide comment audit (44 WHAT comment lines removed in 25 files, comment-only; locked test files untouched, 273/273 locks match) and path scan of the diff, the change dirs and untracked files: no real machine path. Gates after it: clippy clean, cargo test 4840/0/6, fmt clean, tsc clean, pnpm test 2749 passed, openspec validate valid for all 12 changes.
