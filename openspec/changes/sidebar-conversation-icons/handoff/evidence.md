# Evidence — sidebar-conversation-icons (FRI-676)

- iprev opus R1: 18 findings (3 high) applied before Red (handoff/iprev-r1-review.md).
- Red (sonnet): clear_conversations_tests.rs, crossSessionBlink.test.ts, sidebarConversations.test.ts, sidebarHintsClear.test.ts.
- Builder (sonnet): cargo test 2466 passed; vitest 163 files / 1733 tests; clippy/fmt/tsc clean; gates PASS. Deviation: `sidebarHints.test.ts` (unlocked) updated for the new hint.
- Review (sonnet): 6 Important + 10 nits. Spec/design D5 changed (stable icon order, menu guard, scoped selector, dialog semantics, toast on none). Ruling: the locked "blinking first" ordering test was updated by the test-writer to the new stable order. New Red: sidebarConversationsReview.test.ts, crossSessionBlinkReview.test.ts, clear_conversations_review_tests.rs.
- Accepted (documented in D5): `X` matches KeyX or key x (WebKitGTK); pending-delivery note counts old undelivered messages; scan per refresh.
- Ruling: the locked none-plan assertion predates the toast requirement; the orchestrator added `toast` to its expected object (one line), re-locked.
- After review fixes: clippy clean; `cargo fmt --check` clean; cargo test 2468 passed; tsc clean; vitest 165 files / 1745 tests passed; work gates all PASS (Red locks 7/7).
- Walk pending (tasks 5.4, 5.5).
