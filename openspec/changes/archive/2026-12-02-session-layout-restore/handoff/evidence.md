# Evidence

## Baseline

Merged branch (FRI-639 and FRI-640 code in), gates on 2026-12-02: vitest 1206 green, `npx tsc --noEmit` clean, build green, clippy clean, `cargo test` 2055 green.

## Red

Test-writer run, with minimal neutral stubs so every test compiles and fails on an assertion.

- Rust `src-tauri/src/db/session_layout_tests.rs`: 8 tests, 7 red, 1 green (`first_start_has_no_saved_layout`, vacuous against the stub). Plus the moved version assertion in `db/mod.rs` (`fresh_db_migrates_to_latest_version_with_022_schema`, now 34): red. `cargo test`: 2055 passed, 8 failed.
- vitest: 7 new files, 64 new tests, 52 red, 12 green (vacuous against the stubs: negative or no-op expectations). Full run: 1218 passed, 52 failed; `npx tsc --noEmit` clean.
  - `src/lib/layoutPersistence.test.ts`: 20 tests, 15 red
  - `src/lib/launchQueue.test.ts`: 11 tests, 8 red
  - `src/components/terminal/gatedSpawn.test.ts`: 15 tests, 13 red
  - `src/stores/layoutPersistence.test.ts`: 15 tests, 13 red
  - `src/stores/layoutPersistenceThrow.test.ts`: 1 test, 1 red
  - `src/stores/panesReplaceLayout.test.ts`: 2 tests, 2 red

## Build

- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing `pulldown-cmark` unused-dependency manifest warning). `cargo test`: 2063 passed, 0 failed.
- `rustfmt --edition 2024 --check --config skip_children=true` on the 5 touched `.rs` files: clean.
- `vitest run`: 115 files, 1270 tests passed. `npx tsc --noEmit`: clean. `pnpm build`: built.
- `work-gates.sh main session-layout-restore`: 5 SKIP (no manifest change), 6a/6b/6c/6d PASS, 2 PASS (7 red locks unchanged).
- Gate 4 (insecure-defaults, risk critical): no env fallbacks or secrets in the diff; `save_session_layout` input is a typed struct re-validated in `SessionLayout::validate` (version 1, at most 16 panes, no duplicate pane session, focus in range, at most 500 tabs); the write is a parameterized upsert (`params!`); a corrupt or invalid stored row reads as no layout (fail-safe). No findings.
- Comment audit: every added comment states a WHY.

## Rulings

- 2026-12-02 orchestrator: locked test `gatedSpawn.test.ts` "settles once on the first update with a non-blank cell" rewritten by the test-writer because review finding A1 superseded settle-on-output (design Revision 3); Builder did not touch it.

## Review fixes

- `rtk proxy npx vitest run`: 118 files, 1280 tests passed. `npx tsc --noEmit`: clean. `pnpm build`: built.
- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing `pulldown-cmark` manifest warning). `cargo test`: 2063 passed, 0 failed.
- Comment audit of `git diff -U0 3f3276b1`: every added comment states a WHY.
- work-gates: 5 SKIP, 6a/6b/6c/6d PASS, 2 PASS (10 locked files unchanged). `openspec validate`: valid.

## Re-review nits

- `rtk proxy npx vitest run`: 118 files, 1280 tests passed. `npx tsc --noEmit`: clean. `pnpm build`: built.
- `work-gates.sh main session-layout-restore`: 5 SKIP, 6a/6b/6c/6d PASS, 2 PASS (10 locked files unchanged). `openspec validate`: valid.
- Comment audit of `git diff -U0`: every added comment states a WHY.

## Walk 1 Red

Stubs (no-op) added so the tests fail on assertions: `src/stores/restoreFocusClaim.ts`, `src/lib/agentStatusReady.ts`. `npx tsc --noEmit` clean. `agent:status-update` carries the Nergal session id: `server.rs` emits `session_id: nergal_session_id.unwrap_or(session_id)` for both the Claude Code statusline and the agent-agnostic `AgentStatus` (Codex).

Failing: `restoreFocusClaim.test.ts` 5 (honoring and replacing the claim), `agentStatusReady.test.ts` 1 ("releases the in-flight id on the first status update of that session, without waiting for the timeout"). The cancel, other-session and timeout cases pass against the stubs by design. Full run: Test Files 6 failed | 117 passed; Tests 23 failed | 1293 passed.


## Walk 1 Build

W4 `restoreFocusClaim.ts` is armed by `restoreLayoutOnce` for the focused restored session, cancelled by a capture-phase pointerdown or keydown, and honored from `terminalService`'s ready listener (set in `TerminalManager.tsx`). W5 `agentStatusReady.ts` is called from the `agent:status-update` listener in `hooks.ts`.

```
pnpm test: 123 files, 1316 tests passed
npx tsc --noEmit: clean
pnpm build: built
cargo clippy -- -D warnings: exit 0
cargo test: 2065 passed, 5 ignored
work-gates session-layout-restore: 6a PASS, 6b PASS, 6c PASS, 6d PASS, 2. Red locks PASS (12 locked files unchanged)
```
