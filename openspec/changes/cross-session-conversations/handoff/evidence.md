# Evidence — cross-session-conversations (FRI-675)

- iprev opus: R1 15 findings (4 high), R2 11 (1 high); all applied before Red.
- Red: Rust (conversations_tests.rs, liveness_changed_tests.rs) and TS (sessionColors, crossSessionConversations, crossSessionPanel tests). Ruling: the TS test-writer updated 4 older suites (thread ids → conversation keys); FRI-659's locks re-hashed.
- Builder (sonnet): cargo test 2448 passed; vitest 158 files / 1679 tests; clippy/fmt/tsc clean; gates PASS.
- Review (sonnet): 8 Important + 7 nits. Spec/design changed for sticky color slots (D10) and seen marking (D11). Ruling: `sessionColors.test.ts` rewritten by the test-writer for the sticky-slot contract. New Red: conversations_review_tests.rs, liveness_review_tests.rs, crossSessionPanelReview.test.ts, crossSessionConversationsReview.test.ts.
- Ruling: one sticky-slot expectation contradicted the other locked tests (B/C expected slots 1/2 while A/D held 0/1); the test-writer corrected it to 2/3, intent kept; re-locked.
- Deviation accepted: `mark_dead_if_notes` → `Option<Vec<String>>` needed `.unwrap_or_default()` at call sites in 5 unlocked older suites; `forget_session` → bool needed a statement closure in turn_owner_tests.rs.
- After review fixes: clippy clean; `cargo fmt --check` clean; cargo test 2457 passed; tsc clean; vitest 160 files / 1691 tests passed; work gates all PASS (Red locks 13/13; FRI-659 locks 5/5 still PASS).
- Walk pending (tasks 5.4, 5.5).
