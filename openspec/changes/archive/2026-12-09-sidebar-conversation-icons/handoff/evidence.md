# Evidence — sidebar-conversation-icons (FRI-676)

- iprev opus R1: 18 findings (3 high) applied before Red (handoff/iprev-r1-review.md).
- Red (sonnet): clear_conversations_tests.rs, crossSessionBlink.test.ts, sidebarConversations.test.ts, sidebarHintsClear.test.ts.
- Builder (sonnet): cargo test 2466 passed; vitest 163 files / 1733 tests; clippy/fmt/tsc clean; gates PASS. Deviation: `sidebarHints.test.ts` (unlocked) updated for the new hint.
- Review (sonnet): 6 Important + 10 nits. Spec/design D5 changed (stable icon order, menu guard, scoped selector, dialog semantics, toast on none). Ruling: the locked "blinking first" ordering test was updated by the test-writer to the new stable order. New Red: sidebarConversationsReview.test.ts, crossSessionBlinkReview.test.ts, clear_conversations_review_tests.rs.
- Accepted (documented in D5): `X` matches KeyX or key x (WebKitGTK); pending-delivery note counts old undelivered messages; scan per refresh.
- Ruling: the locked none-plan assertion predates the toast requirement; the orchestrator added `toast` to its expected object (one line), re-locked.
- After review fixes: clippy clean; `cargo fmt --check` clean; cargo test 2468 passed; tsc clean; vitest 165 files / 1745 tests passed; work gates all PASS (Red locks 7/7).
- Walk pending (tasks 5.4, 5.5).

## Walk revision 1 (2026-12-09) — Red locks

Ruling: walk feedback changed the contract (Revision 1 in design.md). The test-writer added new Red tests and edited only the locked assertions that contradict the new contract (crossSessionPanel.test.ts rowLabel now lists every participant with the active session last; crossSessionBlink.test.ts timings 4 s → 10 s). Locks re-hashed with `git hash-object`.

## Walk revision 1 (2026-12-09) — build, gates, review

- Builder (sonnet): `npx tsc --noEmit` clean; `pnpm test` 171 files / 1780 tests passed; `pnpm build` OK.
- Ruling: `src/stores/leader.test.ts` "does not enter raw mode when Ctrl is held with period" flipped: it contradicted the new lean Red test (Ctrl held from the leader press). The leader-cancel check still runs first, so a leader rebound to `Ctrl+.` still cancels.
- Review (sonnet, code-reviewer): 1 medium (font load probe was empty text, so a unicode-range face never loaded), 4 low (stale metrics on atlas rebuild, picker cursor off-screen + unclamped index, glow overlay painted over row content, test-only `listen` stub in production code), 2 nits (G picker focus return; comments OK). All fixed: PUA probe `` + logged catch; remeasure before rebuilding the atlas; scrollIntoView + clamp; `isolate` row + `-z-10` overlay; stub moved to `src/test/setup.ts` (vitest setupFiles), `src/lib/tauri.ts` reverted; panel root refocused when the G picker is cancelled.
- After fixes: tsc clean, 1780 tests passed, gates PASS, locks unchanged.
