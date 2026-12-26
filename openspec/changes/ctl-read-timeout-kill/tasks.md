Tests go in `src-tauri/src/ctl/commands/blocking_kill_tests.rs` (`cfg(all(test, unix))`). They use real `git` aliases that run a shell, and a stub script for `gh`. Each test kills the processes it leaves behind.

## 1. The deadline kills the group

- [x] 1.1 Test (Red): "A hung read is killed and frees its slot", "A grandchild dies with its read", "A process that ignores the first signal is still killed"
- [x] 1.2 Add `worktree/read_run.rs` with the deadline guard, the `Git` wrapper, the runner and the non-unix stub (plan step 1)
- [x] 1.3 Return `Git` from `git()`, send the `core.sshCommand` probe through the runner, and move `kill_group` (plan step 2)
- [x] 1.4 Install the deadline in `run_read_with` (plan step 3)

## 2. Held output

- [x] 2.1 Test (Red): "A grandchild holding the output cannot keep the slot", "A grandchild that left the group cannot keep the slot" (the second is `cfg(target_os = "linux")`)
- [x] 2.2 Drain before reaping, and abandon the pipe readers 1 s after `SIGKILL`

## 3. Chains and locks

- [x] 3.1 Test (Red): "A chain of commands stops at the deadline", "A git status of a read leaves the index unwritten", "A cut git diff leaves no index lock"
- [x] 3.2 Start nothing when no time is left, and set `GIT_OPTIONAL_LOCKS=0` under the read guard

## 4. gh and clean exit

- [x] 4.1 Test (Red): "A hung gh read is killed with its children", "A read process can clean up before it dies", "A cut gh call ends the merge dialog as a timeout" (set the 6 s limit with `s.gf.runtime`)
- [x] 4.2 Route `GhBin::run` through the runner while a read deadline is set, with the earlier deadline and the head cap
- [x] 4.3 Answer `command_timeout` for a marked read and change the `timeout_error` text

## 5. What must not change

- [x] 5.1 Test (Red): "A write outlives the read limit", "A read that ends in time returns its whole output" (both pass before the change; they guard it)

## 6. Review fixes

- [x] 6.1 One runner for `gh`, a reader thread that cannot start is an error, and the timeout message names the hung call

## 7. Verification

- [x] 7.1 Full Rust suite (`wtcargo.sh ctl-timeout full-test`), with `blocking_tests.rs` unchanged and `worktree_env_tests.rs` green (only one assertion message changed)
- [x] 7.2 `cargo clippy -- -D warnings` through `wtcargo.sh`, `rtk proxy cargo fmt --check`, `npx tsc --noEmit`
- [ ] 7.3 CI `windows-check` and `macos-cross-check` pass on the PR
