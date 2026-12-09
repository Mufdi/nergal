# Evidence — cross-session-conversations (FRI-675)

- iprev opus: R1 15 findings (4 high), R2 11 (1 high); all applied before Red.
- Red: Rust (conversations_tests.rs, liveness_changed_tests.rs) and TS (sessionColors, crossSessionConversations, crossSessionPanel tests). Ruling: the TS test-writer updated 4 older suites (thread ids → conversation keys); FRI-659's locks re-hashed.
- Builder (sonnet): cargo test 2448 passed; vitest 158 files / 1679 tests; clippy/fmt/tsc clean; gates PASS.
- Review (sonnet): 8 Important + 7 nits. Spec/design changed for sticky color slots (D10) and seen marking (D11). Ruling: `sessionColors.test.ts` rewritten by the test-writer for the sticky-slot contract. New Red: conversations_review_tests.rs, liveness_review_tests.rs, crossSessionPanelReview.test.ts, crossSessionConversationsReview.test.ts.
- Ruling: one sticky-slot expectation contradicted the other locked tests (B/C expected slots 1/2 while A/D held 0/1); the test-writer corrected it to 2/3, intent kept; re-locked.
- Deviation accepted: `mark_dead_if_notes` → `Option<Vec<String>>` needed `.unwrap_or_default()` at call sites in 5 unlocked older suites; `forget_session` → bool needed a statement closure in turn_owner_tests.rs.
- After review fixes: clippy clean; `cargo fmt --check` clean; cargo test 2457 passed; tsc clean; vitest 160 files / 1691 tests passed; work gates all PASS (Red locks 13/13; FRI-659 locks 5/5 still PASS).
- Walk pending (tasks 5.4, 5.5).

## Walk revision 1 (2026-12-09) — Red locks

Ruling: walk feedback changed the contract (Revision 1 in design.md). The test-writer added new Red tests and edited only the locked assertions that contradict the new contract (crossSessionPanel.test.ts rowLabel now lists every participant with the active session last; crossSessionBlink.test.ts timings 4 s → 10 s). Locks re-hashed with `git hash-object`.

## Walk revision 1 (2026-12-09) — build, gates, review

- Builder (sonnet): `npx tsc --noEmit` clean; `pnpm test` 171 files / 1780 tests passed; `pnpm build` OK.
- Ruling: `src/stores/leader.test.ts` "does not enter raw mode when Ctrl is held with period" flipped: it contradicted the new lean Red test (Ctrl held from the leader press). The leader-cancel check still runs first, so a leader rebound to `Ctrl+.` still cancels.
- Review (sonnet, code-reviewer): 1 medium (font load probe was empty text, so a unicode-range face never loaded), 4 low (stale metrics on atlas rebuild, picker cursor off-screen + unclamped index, glow overlay painted over row content, test-only `listen` stub in production code), 2 nits (G picker focus return; comments OK). All fixed: PUA probe `` + logged catch; remeasure before rebuilding the atlas; scrollIntoView + clamp; `isolate` row + `-z-10` overlay; stub moved to `src/test/setup.ts` (vitest setupFiles), `src/lib/tauri.ts` reverted; panel root refocused when the G picker is cancelled.
- After fixes: tsc clean, 1780 tests passed, gates PASS, locks unchanged.
