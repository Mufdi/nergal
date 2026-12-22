# Evidence: codex-launch-without-update-dialog

## Red

Files: `update_plan_flag_tests.rs` (UPF) and `update_check_tests.rs` (UC) in `src-tauri/src/agents/codex/`, and `src/lib/codexUpdateNotice.test.ts` (TS).

| Scenario | Test | Result today |
|---|---|---|
| A fresh launch skips the update dialog | UPF `a_fresh_launch_skips_the_update_dialog` | FAIL: 0 pairs, expected 1 |
| A resume skips the update dialog | UPF `a_resume_skips_the_update_dialog` | FAIL: 0 pairs, expected 1 |
| An explicit update check choice is left alone | UPF `an_explicit_update_check_choice_is_left_alone` | guard, passes |
| A malformed update check choice still skips the dialog | UPF `a_malformed_update_check_choice_still_skips_the_dialog` | FAIL: 0 pairs, expected 1 |
| An explicit opt-out is respected | UPF `an_explicit_opt_out_is_respected` | FAIL: no update check pair beside the opt-out |
| Versions compare as numbers | UC `versions_compare_as_numbers` | FAIL: `None`, expected `Some("0.100.0")` |
| An equal or older release stays silent | UC `an_equal_or_older_release_stays_silent` | guard, passes |
| An unreadable version stays silent | UC `an_unreadable_version_stays_silent` | guard, passes |
| A newer Codex release shows a toast | UC `a_newer_codex_release_shows_a_toast` | FAIL: `(None, 0 calls)` |
| A newer Codex release shows a toast | TS test of the same name | FAIL: the command is not invoked |
| (requirement: failed request) | UC `a_failed_release_lookup_stays_silent` | FAIL: 0 lookups, expected 1 |
| (requirement: failed or empty answer) | TS `shows nothing for ...` (2 cases) | guard, passes |
| Both update toasts stay visible | TS `describe` of the same name, both orders | FAIL: only `Update available` in the DOM |
| A user who turned the check off gets no request | UC `a_user_who_turned_the_check_off_gets_no_request` | FAIL: the `= true` control case makes 0 lookups |
| A fresh launch enables update_plan | UPF `a_fresh_launch_enables_update_plan` | guard, passes |
| A resume enables update_plan | UPF `a_resume_enables_update_plan` | guard, passes |
| A missing or malformed config enables update_plan | UPF `a_missing_or_malformed_config_enables_update_plan` | guard, passes |
| CODEX_HOME decides the config path | UPF `codex_home_decides_the_config_path` | guard, passes |
| Fresh launch carries --no-daemon; Resume forms carry --no-daemon; Permission presets keep their flags; An older Codex gets no --no-daemon; Resume invokes codex resume; Stored thread id resumes that thread; Manual reopen without a thread id is unchanged | UPF `every_launch_form_keeps_its_arguments_after_the_config_pairs` (scenario titles are the case names) | guard, passes |
| No stored thread id | existing test | guard, passes |

Changes to existing UPF tests: the two named in plan.md now expect the new pair; the single-rule variants of the `update_plan` config and launch modes were merged and renamed after their scenarios. UPF was locked only by the archived change `codex-plan-tasks`.

## Commands

- `cargo test --lib -- launcher_env codex::update_check codex::update_plan_flag pty_env codex::adapter`: 61 passed, 10 failed (8 of this change, 2 of the FRI-714 follow-up).
- `npx vitest run src/lib/codexUpdateNotice.test.ts src/stores/toast.test.ts`: 5 passed, 3 failed.
- `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `npx tsc --noEmit`: clean.
- `scenario-trace.py codex-launch-without-update-dialog`: 23/23.
- TS satisfiability: a throwaway `announceCodexUpdate` with `id: "codex-update"` passed all 5; without the id it failed 3. The stub was restored.

## Stubs

- `src-tauri/src/agents/codex/update_check.rs`: `newer_codex_release` and `find_codex_update` return `None`; `pub mod update_check;` added in `codex/mod.rs`.
- `src/lib/codexUpdateNotice.ts`: empty `announceCodexUpdate`.

## Notes for the builder

- Contracts fixed by the tests: `newer_codex_release(installed: &str, tag: &str) -> Option<String>`, where `installed` is the raw `codex --version` output and the result is the newer version without the `rust-v` prefix. `find_codex_update(installed: Option<&str>, config_text: Option<&str>, fetch_tag: FnOnce() -> Future<Output = Result<String, String>>) -> Option<String>`.
- The command `check_codex_update` answers `string | null` to the frontend, and the frontend calls it through `invoke` from `@/lib/tauri`.
- Remove the `cfg_attr(not(test), allow(dead_code))` lines once the functions are used.
- No test mounts `App`: the once-per-launch call (task 4.3) is only checked by hand.

## Build

Changed:

- `src-tauri/src/agents/codex/update_plan_flag.rs`: `codex_launch_args` adds `-c check_for_update_on_startup=false` unless the config sets the key to a boolean.
- `src-tauri/src/agents/codex/update_check.rs`: version comparison, the lookup decision, and the async command `check_codex_update` (`codex --version` with a 5 s limit; anonymous GET with the updater user agent, 15 s timeout, body capped at 4 MiB).
- `src-tauri/src/lib.rs`: command registered. `src-tauri/src/ctl/coverage.rs`: `NotAgentFacing` row.
- `src/lib/codexUpdateNotice.ts`, `src/App.tsx`: the toast, called inside the existing once-per-launch guard of the update check, so StrictMode's second effect does not repeat it.

Deviations: none. Scenario trace 23/23.

One anonymous GET by hand, outside any test, to size the cap: 345318 bytes, 194 assets, tag `rust-v0.179.0`.

Not verified: no test mounts `App`, so the call of 4.3 is checked only by reading the code; 6.3 (manual walk) is open.

| Gate (`work-gates.sh c7ecb37a`) | Result | Detail |
|---|---|---|
| 2. Red locks | PASS | 3 locked files, 0 edited |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | by the script's heuristic, although the diff adds an outbound request |

| Command | Tail |
|---|---|
| `cargo clippy --all-targets -- -D warnings` | exit 0, `Finished `dev` profile ... in 30.81s` |
| `cargo test` | exit 0, `5003 passed; 0 failed; 6 ignored` (plus three 1-test targets) |
| `rtk proxy cargo fmt --check` | exit 0, no output |
| `npx tsc --noEmit` | exit 0, no output |
| `pnpm test` | exit 0, `Test Files 332 passed (332)`, `Tests 2898 passed (2898)` |
| `pnpm build` | exit 0, `built in 8.77s` |

One run for both changes and the FRI-714 follow-up, on the same tree.

## Review fixes

`update_plan_flag.rs` and its test file are now `launch_args.rs` and `launch_args_tests.rs`; the sections above use the old names. The test content did not change. See `REVIEW.md` for the findings.

## Walk of task 6.3 (2026-12-22, build of 571840aa)

PASS with Codex 0.178.0 while 0.179.0 was the latest: a new session started without the update dialog and answered its first prompt, and one toast named the new release. A second session raised no second toast. With Codex 0.179.0 installed there was no toast.
