# Evidence: codex-thread-switch-notice (FRI-636)

Run from the worktree with the shared cargo target dir.

## cargo clippy --all-targets -- -D warnings

```
exit 0
cargo clippy: 0 errors, 1 warnings
  unused dependency `pulldown-cmark` (1x)   (known, pre-existing)
```

## cargo test

```
exit 0
cargo test: 1916 passed, 5 ignored (5 suites)
```

## rustfmt --edition 2024 --config skip_children=true --check

Files: thread_watch.rs, codex/mod.rs, agents/state.rs, pty.rs

```
exit 0, no diff
```

## npx tsc --noEmit

```
TypeScript: No errors found
```

## pnpm test

```
Test Files  81 passed (81)
     Tests  895 passed (895)
```

## Voseo sweep on src/components/session/CodexThreadNotice.tsx

```
no matches
```

## Locked hashes (git hash-object vs recorded)

codex-thread-switch-notice .red-tests: 4 of 4 match (thread_watch_tests.rs, state_thread_state_tests.rs, pty_thread_check_tests.rs, codexThreadNotice.test.ts).

codex-thread-resume .red-tests: 11 of 11 match.

## Review fixes (root-thread rule, epoch, notice copy)

```
cargo clippy --all-targets -- -D warnings -> 0 errors (known unused dependency `pulldown-cmark` note)
cargo test                                 -> 1943 passed, 5 ignored (5 suites)
rustfmt --edition 2024 --config skip_children=true --check src/pty.rs src/agents/state.rs src/agents/codex/rollout_resolver.rs src/agents/codex/thread_watch.rs -> clean
npx tsc --noEmit                           -> No errors found
pnpm test                                  -> Test Files 81 passed (81), Tests 897 passed (897)
voseo grep on src/components/session/CodexThreadNotice.tsx -> no matches
.red-tests hashes (git hash-object or sha1sum, per entry): codex-thread-resume 16 of 16 match, codex-thread-switch-notice 4 of 4 match
```

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
