---
type: review
feature: agent-worktree-no-default-cap
reviewer: adversarial
reviewed_at: 2026-12-28T01:55:00-03:00
verdict: FAIL
---

# Review — agent-worktree-no-default-cap

## Diff scope

- Files changed: 12 under `src-tauri/` · LOC: +130 / -34, plus the proposal, tasks and two spec deltas.
- Includes the unrelated fix of the flaky search test (`git_files/{mod,search}.rs`, `search_tests.rs`).
- Method: reading only. No test was run.

## Important

1. [Important] `src-tauri/src/ctl/commands/search_tests.rs:95` — The fix of the flaky test can itself be flaky. `DB_FREE_AT_ENGINE_START` is one list for the whole test process, and every `search.global` call from any test adds an entry with the address of its database (`git_files/search.rs:220`). Entries are never removed. When another test ends, its database is freed and the allocator can give the same address to the database of this test. The filter then also finds the old entry, `seen` becomes `[true, true]`, and `assert_eq!(seen, [true])` fails although the lock was free. The transcript tests all call `search.global` through `transcript_support.rs:121`, in parallel in the same binary, so this is possible in a normal run. I inferred it from the code and did not reproduce it. → Store `Weak<Mutex<Database>>` (`Arc::downgrade(&db)`) instead of the address and compare with `Weak::ptr_eq`. A live `Weak` keeps the allocation, so its address cannot be reused. plan-covered: no

## Nits

1. [Nit] `src-tauri/src/ctl/spawn_guard.rs:82` — A free disk of `0` means "unknown" and skips the disk check. `free_disk_bytes` (`src-tauri/src/mcp/worktree_sessions.rs:1013`) returns `0` when the disks cannot be read, and also when the disk is completely full. This is older than the change, but with the default cap gone no other limit looks at the state of the workspace in that case; only the rate, in-flight and auto-approval limits remain. The proposal names the 2 GiB check as one of the limits that still bound agents. → Make the value an `Option<u64>`, so that a full disk is refused and only an unreadable one is let through. This can be a separate issue.

## Compliance

- [x] No cap by default — `spawn_guard.rs:79`; tests `spawn_guard_tests.rs` and `session_tests.rs` (`no_cap_by_default`).
- [x] Cap refusal says how to remove it — `commands/session.rs:70`.
- [x] Unreadable worktree list refuses the call without a cap — `spawn_guard.rs:77` runs before the cap test; message at `commands/session.rs:78`.
- [x] Many worktrees without a cap are approved at once — `mcp/worktree_sessions.rs:535` passes the same value to the same guard; the test creates real worktrees.
- [x] A cap above 0 still refuses `session.create`, `session.create-worktree`, `branch.open-session` and `worktree.approve`. The fixtures now set the cap explicitly, and their counts and assertions did not change.
- [x] A cap change asks the user in both directions — `commands/settable.rs:124` marks the key as destructive for any value, `0` included.

## Checked with no finding

- `DEFAULT_AGENT_WORKTREE_CAP` has no remaining use. The only current text that still says "8" or "eight" is in the two main specs (`agent-control` and `agent-spawned-worktrees`), and the deltas replace those sentences on archive.
- The gate warning (`worktree_sessions.rs:1060`) already treated `0` as no cap, so the gate and the guard now agree.
- The rate, in-flight and auto-approval checks do not depend on the cap. The auto-approval budget counts live sessions, not worktrees, so worktrees of ended sessions can accumulate. That follows from the decision in the proposal.
- In the copied requirements, only the sentences about the cap differ from the main specs.

## Harness entropy check

- Speculative abstractions? No · WHAT-comments? None · New deps? No.
- All boxes in `tasks.md` are still open, 1.1 to 1.5 included, although their code is present.

## Verdict

FAIL — 1 Important and 1 Nit. The cap change itself is correct and complete, and I found no defect in it. The Important finding is only in the test fix that travels with it: it replaces a timing dependency with a dependency on memory addresses.
