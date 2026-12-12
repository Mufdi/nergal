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
