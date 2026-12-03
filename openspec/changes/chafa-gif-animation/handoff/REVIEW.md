# Review: chafa-gif-animation (FRI-646)

## Adversarial (opus, 2026-12-03) — VERDICT: FIX → fixed

### Important

- **I1. A program could pre-claim a future gate id.** Gate ids are predictable (`u32::MAX - 1` downward). A program that placed `i=4294967294` first, plus `CSI L` moves, made the intact check trust the program's cells. A refund then freed nothing while wezterm kept the real frame in moved rows. Repeated, this leaked one frame per cycle past the byte cap.
  - Fix (`c88e7b11`): the gate keeps `program_ids`, every id that a program's kitty action brought to the emulator; `assign_gate_id` skips them (`kitty_gate.rs:355`). The set grows only with forwarded actions, so the lifetime caps bound it. Spec, design D2 and a regression test (`an_id_the_program_used_first_is_never_handed_out`) were added.

Spec conformance: every requirement and scenario of the delta spec has an implementing path and a test.

### Nit (all fixed)

1. No test pinned "a frame that fits only after the refund is dropped" → new scenario and guard test `a_frame_that_fits_only_after_the_refund_is_dropped`.
2. `perform_with_sixel_rows` copied every batch → passes the original batch when there is no sixel.
3. `settle_replacement` doc comment restated the code → now WHY only.
4. Stale line anchors in design.md and implementation.md → re-anchored; implementation.md has a post-implementation anchors section.
5. Hard-to-read stack filter → `skip.is_none_or(...)`.

## Security

Not run: `risk_tier` is medium and the diff touches no auth, session, crypto, SQL, env or secrets handling, and fetches no URL.

## Frontend

Not run: no UI file changed.
