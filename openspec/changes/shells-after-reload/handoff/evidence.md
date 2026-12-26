# Build evidence: shells-after-reload (FRI-783)

## Suites

- Rust full suite (batch cargo wrapper, `full-test`): 5286 passed, 0 failed, 6 ignored in the main binary; the other test binaries pass. No load-sensitive report.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --check`: clean.
- `npx tsc --noEmit`: clean.
- vitest, 3 shards: 138, 138 and 137 files passed; 1191, 1158 and 1009 tests passed (3358 total), 0 failed.

## work-gates.sh 761d9a77 shells-after-reload

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical: run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 8 locked file(s), 0 edited by a later change |

## scenario-trace

`scenario-trace: 28/28 scenarios named by a test`

## Task 3.4 ruling

The lead renamed three existing tests in `src/stores/panesShell.test.ts` and `src/lib/layoutPersistence.test.ts` and locked both files. Only titles changed (checked in the diff).

## Deviations and notes

- `openspec validate` passes, with two warnings for long requirement text (not edited).
- Docs: `docs/shortcuts.md` and `docs/patterns.md` (shell pane) changed. `docs/architecture.md` says nothing about this behavior, so it did not change.
- `EnvShellDef` test literals got `shell_id: None` in `db/mod.rs` and `commands/workspaces_sessions_core_tests.rs`.
- The agent control schema of `session.set-env-shells` still refuses `shell_id`: tabs set there are saved without ids, the accepted edge of the plan.

## Open

- Walk tasks 7.3 to 7.5.
- Not covered by tests: the reattach call after the restore, the end-of-file use of `shell_exit_is_current`, the crash hook loading the marked address with IPC, the retired instance dropping without a signal.

## Review round 1 (adversarial: PASS_WITH_NOTES, 0 important, 5 nits)

- Fixed by the lead: the notice follows the number of waiting shells and keeps one history entry (`shellReattachNotice.test.ts`); `pane.open-shell` and `pane.split` read the layout after the capacity (`paneAddRace.test.ts`); a session without shells takes no terminal lock; the non-goals name `layout.get`.
- Accepted: "Shell exit retires its tab" is not copied into the delta. The added requirement of the same spec names it as the general rule and states the exception.
- Targeted run: 253 vitest tests, 3 Rust tests, tsc and fmt pass; 29/29 scenarios. The whole suites run again on the merged branch.

## Review round 1 (security: PASS_WITH_NOTES, 1 important, 1 nit; gate 4 PASS)

- Fixed: the marked address adds a history entry, so the mouse Back button would load the interface again. The interface stops the default action of the mouse history buttons (`historyButtons.test.ts`).
- Accepted: the archive question retires an ended shell whose background job keeps the terminal open. The job survives; the plan names it.
