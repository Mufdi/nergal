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
