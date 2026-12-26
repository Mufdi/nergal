---
type: review
feature: ctl-read-timeout-kill
reviewer: adversarial
reviewed_at: 2026-12-26T11:18:58-03:00
verdict: PASS_WITH_NOTES
---

# Review: ctl-read-timeout-kill (FRI-775)

Base 9ba05e3a, uncommitted. 4 tracked files (+66/-31), plus `worktree/read_run.rs` (320) and `blocking_kill_tests.rs` (441). `handoff/evidence.md` was not read.

## Important

None.

## Nits

1. [Nit] `src-tauri/src/worktree.rs:241-243` - On unix `run_bounded` no longer runs in production. The only production caller of `with_deadline` is `read_gh` (`ctl/commands/git_files/ship.rs:44`), and its five uses (`ship.rs:135,163,171,191`, `prechecks.rs:308`) all run inside the network read pool, so they go to `run_in_read`. The tests in `worktree_env_tests.rs:229-337` install no `ReadDeadline`, so they now check only the unused path: stdin at end of file, killed grandchild, large output with the head cap, chained deadline, `GH_PROMPT_DISABLED` and detach. Concrete gap: remove `apply_no_prompt(&mut command, true)` from `run_in_read` (`worktree.rs:255`) and I find no test that would fail (by search; not run), while `gh` in a read could ask for input again. The guard test message "GhBin must reuse the reclaim runner" (`worktree_env_tests.rs:384`) is also untrue now. The plan names the second runner, not that the first one goes dead. -> At least add a `gh` test under `ReadDeadline` for the prompt variables and the large output; better, make `GhBin` use one bounded runner and drop the Linux `run_bounded` with its `RunExtras`.
2. [Nit] `src-tauri/src/ctl/commands/blocking.rs:78-80` - A `gh` call cut at its own deadline used to answer `command_timeout` with "gh pr list timed out" (also `gh pr view`, `gh pr diff`, `gh auth status`, `gh pr checks`). The mark now replaces that with "the command did not finish in time; part of its work may still be running". Input: `pr.list` with a hung `gh`. The agent loses which call hung, and reads that work may still run although the group was just ended. The reason code is unchanged. -> When the read is marked and the closure returned an error that contains "timed out", keep its message under `command_timeout`; otherwise use the generic text.

## Points the lead asked to settle

**`gh` cut at its own deadline while the read has time left**

| Caller | Before | Now |
|---|---|---|
| `pr.status` (auth probe and view), `pr.list`, `pr.diff`, `pr.checks` | `command_timeout`, message names the call | `command_timeout`, generic message (nit 2) |
| `pr.merge` / `pr.auto-merge` precheck | `failed`, "gh pr view failed:" with an empty cause | `command_timeout`, no dialog |

A cut auth probe is still not cached: `ship.rs:140-147` returns before the insert. The answer arrives up to about 3 s after the `gh` deadline (55 s), so still inside the 60 s limit.

**`git()` callers outside a read.** Unchanged. `output_of` falls back to `Command::output` and `Git::status` to `Command::status`, so `status()` keeps its inherited stdio. No `setsid` is added, and `GIT_OPTIONAL_LOCKS` is set only under `NoPrompt::for_read`, whose only production caller is `run_read`. Effects run on a new thread with no deadline (`blocking.rs:106-117`).

**Swallowed errors.** All end as `command_timeout` through the mark: `git_line`/`repo_state`/`stash_row` (`pins.rs:31-58,137`), `cleanup_preview_core` (`workspaces_sessions.rs:1209-1210`, where a cut would otherwise show "0 commits, clean" in the delete dialog), the `core.sshCommand` probe, and the `unwrap_or` reads of `worktree.rs`. Two callers swallow the resulting `CtlError` itself, as the plan accepts: `target_lines` shows branch `unknown`, and a session-scoped `pr.merge` ends as `invalid_args`.

**Other threads.** I found no read closure that starts `git` or `gh` on another thread. The reader threads of the runner start no process.

**Signals.** `SIGTERM` and `SIGKILL` go out before `child.wait()`, and only when no `try_wait` returned a status, so the leader is still unreaped. `kill_group` now refuses ids 0 and 1. For reclaim this changes nothing in practice, because it passes the id of a child it spawned.

**Early returns.** Only a failing `try_wait` or `wait` on our own child would leave a process; not realistic. A process that left the group keeps up to two reader threads until it writes or exits, as the plan says.

**`Deref`.** It gives `&Command` only. `spawn`, `output` and `status` need `&mut`, the inner field is private and `Command` is not `Clone`, so no caller can escape the deadline.

**Probe** (the real `read_run.rs` compiled alone with `rustc` and a small `libc` shim, 500 ms deadline, own processes only):

| Case | Returned after | Result |
|---|---|---|
| hung | 0.50 s | cut |
| ignores `SIGTERM` | 2.50 s | cut |
| child that left the group, silent or writing | 3.50 s | cut, reader threads gone once it ended |
| cleans up for 300 ms on `SIGTERM` | 0.80 s | cut, cleanup finished |

The guard clears after use. Cost: about 0.5 ms more per `git` call (0.84 to 1.38 ms).

## Spec conformance

| Requirement | Code |
|---|---|
| A timed out read ends its processes | `read_run.rs:143-206` (own session, `SIGTERM`, `SIGKILL`), `worktree.rs:16-33,155-156,235-264`, `blocking.rs:70-75` |
| A timed out read frees its slot | `read_run.rs:149-152` (nothing starts late), `180-187` and `Pipes` (held output), `blocking.rs:78-80` (mark) |
| The deadline changes only the read pool | `worktree.rs:28-29`, `read_run.rs:120-123` and `Git::status`, `blocking.rs:106-117` |

Each of the 13 scenarios has a matching test in `blocking_kill_tests.rs`. `openspec validate` passes. No doc under `docs/` describes the old behaviour.

## Not run

Cargo (reserved for builders): the Rust suite, clippy, and the Windows and macOS checks. I read the non-unix stub but did not compile it. Task 6.3 (CI) is still open.

## Harness entropy check

Speculative abstractions: no. WHAT comments: no. New dependencies: no.

## Verdict

PASS_WITH_NOTES. Kill order, slot release, marking and the unchanged window and effect paths hold by reading and by the probe. Nit 1 is the one worth fixing before merge, because the live `gh` path has no test for prompt refusal.

---
type: review
feature: ctl-read-timeout-kill
reviewer: security
reviewed_at: 2026-12-26T11:22:40-03:00
verdict: PASS_WITH_NOTES
---

# Review: ctl-read-timeout-kill (FRI-775), security

## Diff scope

Base 9ba05e3a, uncommitted. 4 tracked files (+66/-31), plus `worktree/read_run.rs` (320 lines) and `blocking_kill_tests.rs` (441). `handoff/evidence.md` was not read. `worktree_env_tests.rs` was ignored as asked. Paths below are under `src-tauri/src/`.

Method: source reading, plus a throwaway binary built with `rustc` from the real `read_run.rs` (a small stand-in for the `libc` crate, `panic=abort` as in the release profile). It signalled only its own children, and its folder is removed. Cargo was not run. macOS was not tested.

## Important

None.

## Nits

1. [Nit] `worktree/read_run.rs:274` - A reader thread that cannot start aborts the whole app. `std::thread::spawn` panics on failure, and the release profile has `panic = "abort"` (`Cargo.toml:179`). The old `Command::output` started no thread and returned an error.
   - Input: any ctl read while the process is out of threads or address space. One way to get closer to that: a repository config whose filter starts a process with `setsid` that keeps the output open. Each such read leaves up to 2 threads and 2 descriptors in the app until that process exits (`read_run.rs:277-281`, accepted in the plan), and the pool slot no longer limits how many add up.
   - Boundary: agent session to the user's window. It is a nit because whoever controls that git config already runs code as the user and can stop the app directly. Repository content alone cannot set it.
   - Result: exit 134 (abort), so the window and every session in it would end.
   - How checked: probe under `ulimit -v` 4500K to 6500K printed "failed to spawn thread" and exited 134; at 8000K it worked. The accumulation to exhaustion was not reproduced.
   - Smallest fix: `std::thread::Builder::new().spawn(..)`, and on error end the group, reap the child and return the `io::Error`. A cap on abandoned readers is optional.
2. [Nit, predates the change] `worktree/read_run.rs:124` - `git` output has no size limit (`usize::MAX`), and the text is cut only after it is all in memory (`ctl/commands/git_files/git.rs:85-89`).
   - Input: `git.diff` on a hostile repository with a large, highly compressible text file that was changed in the worktree.
   - Boundary: repository content to the memory of the user's window.
   - Result: a 612 KB `.git` made `git diff HEAD -- f` print 150,000,089 bytes. An out-of-memory crash was not attempted.
   - How checked: real git 2.34.1 in a temporary repository. The base code also read everything with `Command::output`; the deadline now limits it in time, so this is no regression.
   - Smallest fix: a separate issue that gives display-only reads a head cap. Do not cap every `git` call: `pins.rs` fingerprints `ls-files -s`, and a silent cut there would weaken the check after the dialog.

## Correct

**Signal target**
- Signals go out only at `read_run.rs:181,183`, both before `child.wait()` at 184 and only while `try_wait` has returned no status. The leader is unreaped, so its id cannot be reused. No code in `src` waits for arbitrary children; the one `waitpid` is a test probe on its own pid (`platform_spawn.rs:118`).
- A `try_wait` error returns at line 172 without a signal, which is the safe side.
- `kill_group` refuses 0, 1 and ids that do not fit `i32`. The `reclaim.rs` calls keep `SIGKILL` and the same targets.
- `setsid` failure is ignored. A freshly forked child is not a group leader, so the first call succeeds; the second one, after `detach_from_terminal`, fails harmlessly. A session leader cannot change its group later. If `setsid` did fail, `kill(-pid)` would find no group and hit nobody, but `wait` would then block. I found no input that reaches this.
- `spawn` returns only after the child has run `pre_exec` and `exec`, so the group exists before the first signal.
- Probe: the leader had pid = pgid = sid. Two bystander processes, one in the caller's group and one in its own, survived two cuts.

**Harm to the user's things**
- All `run_read` callers (`util.rs:127,135`, `prechecks.rs:92,299,310,467,472`) were followed. None runs fetch, push, commit, merge or a ref update. Effects use `run_effect`, on a thread without a `ReadDeadline`.
- The kill does not touch a lock held by another process. A `SIGKILL` 2 s after an ignored `SIGTERM` can leave `index.lock`; the plan accepts this, and an agent with write access to the repository can create that file anyway.
- An ssh master or `gpg-agent` that made its own session is outside the group. A `credential-cache` daemon first started by a cut read would be in it. The only path I see is a lazy fetch in a partial clone; the cost is a new login or a new cache entry, not a lost stored credential. From reading, not tested.
- A child left by a successful read is not signalled, because the leader is reaped by then.

**Consent dialogs**
- A cut fails closed. `blocking.rs:78-80` looks at the mark before the closure's result, so `cleanup_preview_core` cannot show "uncommitted changes: no" from a cut call (`unwrap_or(false)`), and the pin check cannot compare empty values.
- `target_lines` still shows `unknown` for a cut branch read. Same as before, and in the plan.

**Threads, slots, memory**
- The deadline is taken before the wait for a permit, and nothing starts after it. A slot is held at most about 3 s past the deadline (2 s + 1 s), unless the leader cannot die (blocked disk), as before.
- Abandoned readers end at the next write or at end of file. Probe: threads and descriptors returned to the starting count after the holders exited.
- The guard is restored on drop, so a reused pool thread keeps no old deadline.

**Environment of reads**
- `git()` keeps `core.fsmonitor=false`, `core.hooksPath=/dev/null` and the prompt refusal, and adds `GIT_OPTIONAL_LOCKS=0` for reads only.
- `run_in_read` calls `apply_no_prompt(.., true)`, so `GH_PROMPT_DISABLED`, `GIT_TERMINAL_PROMPT`, `SSH_ASKPASS_REQUIRE`, `GCM_INTERACTIVE` and the ssh batch mode still apply. Standard input is null.
- `git` started by `gh` gets neither the `-c` settings nor `GIT_OPTIONAL_LOCKS`. This was already so on the old `gh` path.
- If the `core.sshCommand` probe is cut, it answers "not configured", but the read is marked and starts nothing more.

**Secrets in errors**
- A cut `git` returns only "timed out". Probe: a dummy token on stderr did not appear in the error. A cut `gh` read answers with the fixed text, so its partial stderr is dropped. Errors of calls that were not cut are unchanged.

**`unsafe`**
- The `pre_exec` closure calls only `setsid`, allocates nothing and captures nothing. `libc::kill` takes plain integers. Both are sound. The block in `kill_group` has no SAFETY comment, but the line above it gives the reason for the guard.

## Gate 4: insecure defaults

**PASS.** No new secret, credential, permission, debug switch or configuration fallback. The new defaults fail closed: a cut or refused process makes the read `command_timeout`, and a missing `gh` deadline falls back to the read deadline. The non-unix stub keeps the old behaviour with no deadline kill, which the proposal states.

## Harness entropy check

No new dependency and no comment that only repeats the code.

## Verdict

PASS_WITH_NOTES. I found no signal that can reach a process outside the read's own group, no write that the deadline can end, and no secret in the new error text. Nit 1 is worth fixing in this change because it is small and new; nit 2 is older and belongs in its own issue.
