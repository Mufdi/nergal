# Plan: ctl-read-timeout-kill

All paths are under `src-tauri/src/`.

## Decisions

- **The thread that runs the command kills it.** It polls its own deadline. Alternative: the async side kills at its timeout through a shared process id table. Lost: it needs a lock and can signal a recycled id. Alternative: wrap with `timeout(1)`. Lost: macOS lacks it, and held pipes still block.
- **`git()` returns a `Git` wrapper** with `Deref` to `Command` and no `DerefMut`. Its `arg`, `args`, `current_dir`, `env`, `output`, `status` return or use the wrapper. A missing method is then a compile error, not a silent unbounded call. Alternative: a new run method at each call site. Lost: about 100 edits, and a missed one is silent.
- **Drain first, reap last.** The runner waits for both pipes to end before its first `try_wait`. So every signal happens while the leader is unreaped, and its id cannot be reused. A leader that exits early stays a zombie until the pipes end or the deadline. Alternative: `waitid` with `WNOWAIT`. Lost: more `unsafe` for the same result.
- **`SIGTERM`, wait at most 2 s for the pipes to end, then `SIGKILL` the group, then `wait`.** The `SIGKILL` is unconditional, so a process that ignores `SIGTERM` or closed its output dies too. Alternative: immediate `SIGKILL` as `kill_group` does. Lost: `git` cannot remove its lock files.
- **A cut process marks the read.** `ReadDeadline` records every process it kills or refuses to start. `run_read_with` then answers `command_timeout`, whatever the closure returned. This covers a `gh` call cut at its earlier deadline, and callers that swallow a failed `git` call. Alternative: check `timed_out` in the `PrMerge` closure. Lost: the next caller can forget it, and swallowed `git` errors need a second rule.
- **`git diff` relies on `SIGTERM`, not on a lock setting.** `GIT_OPTIONAL_LOCKS=0` stops the index write of `git status` only. `git diff` still refreshes the index under `index.lock` (tested with git 2.34.1). On `SIGTERM` it removes the lock; on `SIGKILL` it does not. Alternative: `-c diff.autoRefreshIndex=false`. Lost: `git diff --name-status` then lists unchanged files with new timestamps as modified, so `git.status` would be wrong (`src-tauri/src/worktree.rs:1267-1274`).
- **One `kill_group`, two wait loops.** `kill_group` moves to `read_run.rs`, takes the signal, and `reclaim.rs` calls it. So the guard that counts one `fn kill_group(` stays green, unchanged (`src-tauri/src/worktree_env_tests.rs:360-384`). The read runner is still a second runner, against the intent of that guard ("GhBin must reuse the reclaim runner"). Alternative: rewrite `run_limited_with` for both uses. Lost: it changes the Docker and window paths, which are out of scope.
- **`gh` inside a read uses the same runner**, with the earlier of `GhBin.deadline` and the read deadline, and keeps the `GH_HEAD_BYTES` cap. Alternative: `run_limited_with`. Lost: Linux only, and it reaps before it drains.
- **After the review: a `gh` call with its own deadline uses this runner too**, inside a read or not. `run_bounded` and `RunExtras` are gone, `run_limited` in `reclaim.rs` serves Docker only, and the bounded `gh` tests of `worktree_env_tests.rs` now check the code that runs. A reader thread that cannot start ends the group and returns an error, because `thread::spawn` would panic and end the app. A cut `gh` call keeps the message that names it.

```mermaid
flowchart TD
  A[read asks to run git or gh] --> B{time left}
  B -- no --> T[TimedOut, nothing starts]
  B -- yes --> C[spawn in own session]
  C --> D{both pipes ended and leader exited before deadline}
  D -- yes --> E[reap, return output]
  D -- no --> F[SIGTERM group, wait pipes up to 2 s]
  F --> G[SIGKILL group, reap]
  G --> H[drain up to 1 s, then abandon readers]
  H --> T
```

## Verified codebase facts

- `run_read_with` drops the join handle at its timeout, and the permit lives in the blocking closure (`ctl/commands/blocking.rs:58-79`).
- `run_read` installs `NoPrompt::for_read` on the blocking thread (`ctl/commands/blocking.rs:81-97`). `run_effect` uses `for_cwd` on its own thread (`ctl/commands/blocking.rs:99-112`).
- `git()` returns `std::process::Command` (`src-tauri/src/worktree.rs:13`). Only the read guard changes its arguments (`src-tauri/src/worktree.rs:81`).
- Inside any guard the child already calls `setsid` (`src-tauri/src/worktree.rs:155-188`), so it leads its own group. A second `setsid` fails harmlessly because the hook returns `Ok`.
- The `core.sshCommand` probe is a separate `Command::new("git")` with no detach (`src-tauri/src/worktree.rs:139-153`).
- `GhBin::run` picks `run_bounded` or `run_unbounded` by its deadline (`src-tauri/src/worktree.rs:231-236`). `run_bounded` kills only on Linux (`src-tauri/src/worktree.rs:253-309`). 
- `run_limited_with` reaps with `try_wait` before it joins the pipe readers (`worktree/reclaim.rs:412`). `kill_group` sends `SIGKILL` at once (`worktree/reclaim.rs:333-337`). The module is Linux only (`src-tauri/src/worktree.rs:1062-1063`).
- `read_gh` sets the `gh` deadline to 11/12 of the read limit, at most 55 s (`ctl/commands/git_files/ship.rs:39-45`). The `PrMerge` closure checks only `out.success`, so a cut call answers `failed` today (`ctl/commands/git_files/prechecks.rs:309-319`, `ctl/commands/blocking.rs:50-52`).
- `timeout_error` says the whole command may still run (`ctl/commands/blocking.rs:43-48`). No test asserts the text.
- `CtlRuntime` changes are open to tests through `git_files_support.rs:104`, so a test can set a 6 s read limit without editing that file.
- `libc` is a `cfg(unix)` dependency (`src-tauri/Cargo.toml:119-120`).
- The `gate()` closures of `ctl/commands/blocking_tests.rs:34-48` start no process. So "the permit stays with the thread" stays true, and no assertion changes.
- `blocking_read_git_tests.rs:13-19` takes `&Command`. `Deref` keeps it compiling.

### ctl commands that run `git` or `gh` in the read pool

Read commands, whose processes can be killed: `git.status`, `git.info`, `git.changed-files`, `git.diff`, `git.commits`, `git.commit-files`, `git.commit-diff`, `git.branches`, `git.pending-merge`, `git.stash.list`, `git.stash.show`, `branch.list`, `branch.commits`, `ship.preview`, `pr.status`, `pr.list`, `pr.diff`, `pr.checks`, `conflict.list`, `conflict.versions`, `conflict.prompt`, `session.worktree-status`.

Write commands that run a read step in the pool. Only that step can be killed. The write runs in `run_effect` and is never killed:

| Write command | Read step in the pool |
|---|---|
| `git.commit`, `git.push`, `git.merge`, `git.complete-merge`, `ship.run`, `pr.create` | repository state for the dialog and the re-check after it (`ctl/commands/git_files/prechecks.rs:634-656`, `pins.rs:96-118`) |
| `git.stash.apply`, `git.stash.pop`, `git.stash.drop`, `git.stash.branch` | stash row (`prechecks.rs:658-681`, `pins.rs:141-160`) |
| `pr.merge`, `pr.auto-merge` | current branch and `gh pr view` (`prechecks.rs:267-330`, `ctl/commands/git_files/rows.rs:431-439`) |
| `session.cleanup-merged` | cleanup preview (`prechecks.rs:447-478`, `cleanup.rs:20`) |
| Any command whose dialog names a session | current branch (`prechecks.rs:83-99`) |

No closure of the read pool runs `fetch`, `push` or another command that changes the repository. `git status` and `git diff` may rewrite the index under a lock; see Decisions.

## Execution order

1. `worktree/read_run.rs` (new): `ReadDeadline` (thread-local guard with the cut mark), `Git`, `kill_group(pid, signal)`, and the runner (null stdin, piped outputs, optional head cap). The runner adds the `setsid` hook itself, so it never depends on the caller. A stub under `cfg(not(unix))` runs `Command::output`. Risk: `killpg` of a wrong id. Mitigation: signal only a positive id of an unreaped child.
2. `worktree.rs`: register the module, return `Git` from `git()`, set `GIT_OPTIONAL_LOCKS=0` when the guard is a read, send the probe and `GhBin::run` through the runner while a `ReadDeadline` is set. Without one, every path stays as today. In `reclaim.rs`, call the moved `kill_group` with `SIGKILL`. Risk: a caller needs a method that `Git` lacks. Mitigation: the compiler names it; add the pass-through.
3. `ctl/commands/blocking.rs`: take the deadline before the permit wait, install `ReadDeadline` inside the blocking closure, answer `command_timeout` when it is marked, change the `timeout_error` text to "the command did not finish in time; part of its work may still be running", register `blocking_kill_tests.rs`.

Edge cases:

- A permit that arrives after the deadline starts no process.
- `target_lines` and `pr_merge` swallow an error of their current-branch read, as today (`prechecks.rs:83-99`, `prechecks.rs:295-304`). In `target_lines` the dialog then shows `unknown`; in `pr_merge` the command ends as `invalid_args` with no dialog (`prechecks.rs:333-341`).
- A `git` that cannot act on `SIGTERM` within 2 s (blocked disk) gets `SIGKILL` and can leave `index.lock`.
- A process that leaves the group keeps running. Its pipe reader threads stay until it exits.
- A successful read leaves a detached child with its own output alone (for example an `ssh` master).

Overlaps: `pr-branch`, `worktree-include`, `fri-723` and `archive-workspaces` also edit `worktree.rs`. Keep the edits there to the lines named in step 2. New `git()` callers from those branches may need one more pass-through on `Git`.
