# Evidence

## Commands and output

- `wtcargo.sh ctl-notices test --lib -- ctl mcp`: `test result: ok. 1789 passed; 0 failed; 0 ignored; 0 measured; 3277 filtered out; finished in 119.66s`. The 15 tests of `notice_tests`, `reason_tests` and `focus_help_tests` show `ok`.
- `wtcargo.sh ctl-notices clippy --all-targets -- -D warnings`: `Finished dev profile`, rc=0.
- `cargo fmt --check` (src-tauri): no output, rc=0.
- `vitest run src/lib/ctl`: `Test Files 35 passed (35)`, `Tests 224 passed (224)`.
- `tsc --noEmit`: no output.
- `git hash-object` of the five locked files matches `.red-tests`.

One `///` comment on `execute_notifying` was removed after the test run (comment only).

## Checked by reading (no test covers them)

- stderr only: `run` calls `run_invocation_with_notices` with `&mut |line| eprintln!("{line}")`. The line has no other consumer; every `println!` in `run` prints the envelope only.
- Elapsed seconds (plan step 4): `talk` takes `started` before connecting; the notice handler passes `started.elapsed().as_secs()` to `waiting_line`, which computes `left = timeout_secs.saturating_sub(elapsed)` and uses the `--timeout` text only when `left` is below the dialog's `timeout_secs`.
- Failed notice write (plan step 3): in `run_ctl_call` an error from `transport::write_frame` breaks the loop, which runs `source.cancel()`, awaits the call and returns `None`, the same path as a closed connection.

## Deviations

- `ConfirmGate` stores the ending phrase of the outcome, not the `ConfirmOutcome`, so the message needs no arm for `Allow` and `Unavailable`. Same messages.
- `talk` is generic over the callback so `run_invocation` keeps a `Send` future.

## Not done

- 6.1 full suites (the lead runs them) and 6.3 walk.

## Review round 1 fixes

- ADV1-1 fixed: the notice write runs under a 2 s tokio timer; a timeout or write error takes the closed-connection path.
- ADV1-2 fixed: `run` writes the line with `writeln!` to stderr and drops the result. Checked by reading; `run` has no test seam.
- ADV1-3 fixed: a frame without `id` that carries `error` is returned as the answer.
- ADV1-4 accepted: the spec sets the text and external terminals share one key today.

Commands:

- `wtcargo.sh ctl-notices test --lib -- ctl mcp`: `test result: ok. 1791 passed; 0 failed; 0 ignored; 0 measured; 3277 filtered out; finished in 70.78s`
- `wtcargo.sh ctl-notices clippy --all-targets -- -D warnings`: `Finished dev profile`, rc=0.
- `rustfmt --check --config skip_children=true` on `mcp/mod.rs` and `ctl/client.rs`: no output, rc=0.
- `git hash-object` of the two new locked files matches the red notes.

## Final gates

- Frontend suite: 355 files, 3050 tests passed. `tsc --noEmit`: no errors.
- Whole Rust suite, run before the review fixes on a machine at load 25 to 30: 5056 passed, 4 failed. The 4 are timing or real-shell tests in `branches`, `git` and `pty`; run alone they pass (4 passed in 1.34 s).
- After the review fixes only `mcp/mod.rs` and `ctl/client.rs` changed: `ctl` and `mcp` tests 1791 passed, clippy clean. The whole suite runs again on the integration build, so task 6.1 stays open until then.
- Gates script: PASS. Scenario trace: 16 of 16. No mutation tool in the repository.
- Walk: see "Walk" below.

## Walk

6.3: installed build, isolated profile, 2026-12-26. `session.delete --timeout 10` printed the wait line on stderr, and the next call named the cooldown.
