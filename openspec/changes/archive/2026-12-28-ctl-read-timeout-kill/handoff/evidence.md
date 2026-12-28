# Build evidence: ctl-read-timeout-kill (FRI-775)

Base: `9ba05e3a`. Nothing committed.

## Tests

- Targeted, `test --lib ctl::commands::blocking`: 22 passed, 0 failed.
- Full Rust suite (`full-test`): 5078 passed, 0 failed, 6 ignored. No LOAD-SENSITIVE test.
- `XDG_CONFIG_HOME` and `XDG_DATA_HOME` pointed at a scratch folder.
- Locked file `blocking_kill_tests.rs`: hash unchanged.
- `clippy -- -D warnings`: clean. `cargo fmt --check`: clean. `tsc --noEmit`: clean.

## work-gates.sh 9ba05e3a ctl-read-timeout-kill (exit 0)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical: run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 1 locked file(s), 0 edited by a later change |

## scenario-trace.py ctl-read-timeout-kill

`13/13 scenarios named by a test`

## Deviations

- vitest not run: no file under `src/` changed.
- `Git` has no `env` pass-through: no caller needs it, so it would be dead code.
- The runner's pipe readers drop their pipe at the next chunk once abandoned, so a process that left the group cannot grow memory without bound.
- `clippy`, `fmt` and the gates ran on the Linux host only. Task 6.3 (`windows-check`, `macos-cross-check`) stays open.
- No spec or doc change: behaviour matches the delta spec.

## Pending for the lead

- Security reviewer and gate 4.
- After the full suite only comments changed in `read_run.rs`.

## Review rounds (lead)

- Adversarial: PASS_WITH_NOTES, 2 nits, both fixed. Security: PASS_WITH_NOTES, 2 nits: the thread spawn is fixed; the missing size limit of `git` output predates the change and is FRI-780. Gate 4 (insecure defaults): PASS.
- Fixes: one deadline runner for `git` and `gh` (`run_bounded` removed), `run_limited` serves Docker only again, readers start with `thread::Builder`, a cut read keeps its "timed out" text under `command_timeout`.
- Ruling: `worktree_env_tests.rs` changed one assertion message, because `run_bounded` no longer exists. The assertion itself is the same.
- After the fixes: `clippy --all-targets -- -D warnings` clean, full Rust suite 5078 passed, 0 failed, 6 ignored, `tsc --noEmit` clean.
- Open: 7.3, CI on the pull request.

## CI

`macos-cross-check` and `windows-check` are green on `main` at 0d789fef (2026-12-28).
