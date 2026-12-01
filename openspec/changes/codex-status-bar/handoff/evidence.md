# Evidence: codex-status-bar

Run from `src-tauri` with `CARGO_TARGET_DIR` pointing at the shared target dir.

## Locked red tests

`git hash-object src-tauri/src/agents/codex/rollout_tail_status_tests.rs` -> `90e57014c418f8d76a228609860ada2b486295de` (matches `handoff/.red-tests`). The in-file test module of `rollout_tail.rs` is unchanged.

## cargo test --lib rollout_tail

```
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 1790 filtered out
```

10 status_tests plus the 7 in-file tests, all ok.

## cargo clippy --all-targets -- -D warnings

```
warning: `nergal` (manifest) generated 1 warning   (known: unused dependency pulldown-cmark, from the rtk wrapper)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.98s
```

## cargo test (full)

```
test result: ok. 1802 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out
```

## rustfmt --edition 2024 --config skip_children=true --check src/agents/codex/rollout_tail.rs

Exit 0 (no diff).

## Comment audit

`git diff -U0 -- src-tauri | grep -nE '^\+\s*(//|/\*|\*)'` shows the rewritten module doc, one WHY comment on `CONTEXT_BASELINE_TOKENS` and the `ingest` doc line explaining `now`.

## Not done

Task 6.4 (walk against a live Codex session) stays open. `npx tsc --noEmit` not run: no frontend file changed.

## Review fixes

- Nit 2: rate cell percentages are clamped to 0..100 (`rollout_tail.rs` RateCell). Red: `rollout_tail_review_tests.rs` (87eb96e7, hash 577ea5d0f59fafcffda158744c060b56d8ef8047), 2 clamp tests failed before the fix.
- Nit 3: the same file pins limit_id absent / case-insensitive, the 285-315 minute tolerance, a missing resets_at and windows missing used_percent or window_minutes.
- Nit 5: `rustfmt --edition 2024 --config skip_children=true --check` on rollout_tail.rs, rollout_tail_status_tests.rs and rollout_tail_review_tests.rs: clean. `cargo test --lib rollout_tail`: 26 passed. Locked hashes unchanged (90e57014..., 577ea5d0...).
- Nit 1 accepted: after an idle reset the cell keeps its value until the next turn; clearing it needs a timer in the status bar and the next turn corrects it.
- Nit 4 unchanged: the replay on resume emits one status per historical record, as before this change; the final state is correct.

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
