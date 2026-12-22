# Evidence: agent-control-git-files

## Baseline

Branch HEAD before this change: `cfdb83d0` (FRI-688 code done). cargo 3374 passed / 6 ignored, vitest 2333 passed, clippy, fmt and tsc clean.

## Red (2026-12-14)

- Rust: 33 test or support files plus the additive `ctl/fake_host.rs` and the `ctl/registry_tests.rs` subset check (rulings in `agent-control-foundation/handoff/evidence.md`). TS: `src/lib/ctl/domainRefresh.test.ts`, `src/lib/ctl/annotationRefresh.test.ts`, `src/stores/planDecided.test.ts`, `src/lib/ctl/handlersSessionRemoved.test.ts`, plus `session.removed` in the foundation's `handlers.test.ts`.
- `cargo test --lib`: 3387 passed, 233 failed, 6 ignored. Every failure is in a module this change adds (31 modules); no earlier test fails. 11 new tests pass against the stubs because they assert a refusal or a no-op.
- `pnpm test`: 2339 passed, 15 failed, all new. `tsc --noEmit`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- `work-gates.sh cfdb83d0 agent-control-git-files`: 2. Red locks PASS (36 files), 6a PASS, 6c PASS, 6d PASS, B5 security reviewer REQUIRED. 6b WARN: 50 `#[allow(dead_code)]` on the signature-only stubs; the Builder removes every one of them as it implements the stubs.

### Notes for the Builder (from the Red writers)

- `applyPlanDecided` lives in `src/stores/planReady.ts` next to `applyPlanReady`, not in `hooks.ts`, so the test imports a light module.
- `RefreshAction` is `{kind:"git"|"tasks"|"plans", sessionId}`, `{kind:"annotations", scope:"plan"|"spec", sessionId, cleared}` or `{kind:"branches", workspaceId}`; the `annotations` domain yields one plan and one spec action.
- The spec says `session.transcript session_id=../x` returns `invalid_args`; the implementation notes imply `unknown_session` for an unknown Nergal id. The test follows the spec; reconcile in the code, not in the test.
- Result shapes the tests assume (`git.diff` → `diff_text`, `plan.get` → `pending_review`, search → `entries`/`counts`) follow the spec where it names them; where a locked test conflicts with the spec, stop and report.
- Not written in Red: the local TCP 401 credential-prompt cases of 1.8 and 2.1, `transcript_core`, the 3 MiB "Large diff is cut" case, the "only the plan content changed" variant of 7.6, and the 7.1 cases for the review slot cleared on release, replacement and claim. Task 0.2 stays open until the 7.1 run exists.

## Build (2026-12-14)

- Rust build left 12 locked tests failing; each was checked against the spec scenario. Final: `cargo test --lib` 3628 passed, 0 failed, 6 ignored; vitest 2354; clippy, fmt and tsc clean.

### Locked-test rulings (orchestrator, 2026-12-14)

| Test | Ruling | Edit |
|---|---|---|
| `conflicts_core_tests::resolve_one_conflicted_file` | Test wrong: during a merge `git diff --cached --name-only` also lists unmerged paths | Asserts that only `b.txt` is still unmerged (`--diff-filter=U`) |
| `cleanup_core_tests::last_root_session_is_refused`, `cleanup_tests::last_root_session_is_refused` | Test wrong: the scenario targets the root session `S0`; the tests deleted `S0` and cleaned a worktree session | Target `S0`. Code: `cleanup_preview_core` now refuses the last root session too, so the `Cleanup` precheck refuses before any dialog (a call that cannot succeed does not ask) |
| `cleanup_core_tests::worktree_removal_fails` | Test wrong: a locked worktree is not a reclaim failure; the directory fallback removes it | Holds a removal claim (`claim_removal`), the real `ReclaimIssue::InProgress` path; Linux-only like the reclaimer |
| `git_tests::read_commands_return_the_core_output_with_the_session_echoed` | Test wrong: `git.commits` is the Tauri op, commits ahead of the target | Adds a commit `work` in the worktree first |
| `branch_tests::list_then_delete_with_the_listed_sha` | Test wrong: `branch.list` lists branches with pending work (spec) | The branch gets a commit. Code bug found by the test: the executor wrote the restore record to the process data dir instead of the confinement `data_dir` (a test run appended to the operator's real record); now uses `ctx.ctl.confinement.data_dir` |
| `ship_tests::pr_list_times_out_instead_of_hanging`, `precheck::tests::a_blocking_precheck_that_hangs_times_out` | Test wrong: a 40 s bound is below the spec's 60 s read limit; the precheck test hung `gh` through `GhAvailable`, which starts no process | Code: `Pools.read_limit` (default `READ_LIMIT`), injected by `Gf::use_pools`/`short_read_limit` at 1 s. The precheck test exhausts the Local pool (0 permits) under `session.cleanup-merged`, whose `Cleanup` precheck runs through that pool |
| `annotation_tests::clear_asks`, `file_tests::write_asks_while_free_mode_is_off`, `task_tests::delete_one_task_asks` | Test wrong: Deny then Allow from the same caller hits the settled 30 s destructive cooldown (FRI-687) | The Allow half uses a fresh fixture |
| ship tests (`ship_pr_core_tests` `commit_change`, `ship_tests::ship_in_free_mode_emits_the_stages`) | Test wrong: the scenario says one file is staged; the builder had added `stage_all` to `git_ship_core`, which the ShipDialog shares (it would commit files the user left unselected) | Tests stage the file; `stage_all` removed from `git_ship_core`, the GUI path is unchanged |

Re-locked: 12 files in `.red-tests`.

### Gates (2026-12-14)

- `work-gates.sh 9a4c90c3 agent-control-git-files`: 2. Red locks PASS (36), 6a PASS, 6c PASS, 6d PASS, B5 security reviewer REQUIRED (run next). 6b WARN, justified: `#[allow(clippy::too_many_arguments)]` on `worktree::ship` (`worktree.rs:1853`): the `GhBin` parameter joined a public signature that already had seven arguments and that the locked Red tests call positionally; folding them into a struct would rewrite locked tests for no behaviour change.
- Comment audit: one WHAT doc comment removed (`ctl/commands/schemas.rs`); the rest state a constraint or are moved pre-existing comments.

## Review round 1 (2026-12-15)

Adversarial and security reviews of `cfdb83d0..f08af84d` both FAILed; the fixer applied every finding (record: the queue's `reviews/agent-control-git-files/fixes-round1.md`). cargo 3679 passed / 6 ignored, vitest 2367, clippy, fmt and tsc clean.

### Locked-test rulings (orchestrator)
- `annotation_tests::a_spec_key_without_a_slash_is_accepted_as_stored_by_the_panel` → `a_spec_key_without_a_slash_is_invalid`: the panel always builds `<change>/<path>` (`src/components/spec/SpecPanel.tsx:125`), so the spec's shape rule holds; `check_args` refuses other keys with `invalid_args` before any dialog.
- `ship_tests` stubs of `gh pr view` now return `headRefOid`, `headRefName`, `baseRefName` and `author`: the merge precheck fails closed when the head fields are missing (security I3), and a real `gh` always returns them.
- Spec text: the "A failed local merge is not ok" scenario says activity outcome `error`, matching the foundation spec and the locked `git_destructive_tests`.

## Review rounds 2-3 (2026-12-15)

- Round 2 fixes 21fe6fad, S-N1 user decision ce3eec63, round 3 fixes + pin sweep b3425c03 (records: the queue's reviews/agent-control-git-files/fixes-round2.md and fixes-round3.md, incl. the pin-sweep table). cargo 3762 / vitest 2372, clippy, fmt, tsc clean.
- Gate 6b now counts 2 lines: the justified `too_many_arguments` allow above, and a false positive: `Iterator::skip` in the write-dialog tail (`.skip(chars.saturating_sub(TAIL_CHARS))`), not a skipped test.
- Security r3 nit 4 (timed-out read keeps its permit), user decision option (b), c7ebb982: ctl reads start git with `core.fsmonitor=false` and `core.hooksPath=/dev/null` (`worktree::git()` under `NoPrompt::for_read`); effects and the Tauri UI keep the repo config. Killing the timed-out read's process group is FRI-703. cargo 3765.
- Known residual races (fixes-round3.md): `git.push` pushes the branch name, not `<oid>:refs/heads/<branch>`, because the push core is shared with the Tauri UI; `git.stash.drop` compares then drops.

## Verify round (2026-12-15)

- Verify review of round 3 (`ce3eec63..c7ebb982`) FAILed with 1 Important and 3 nits; fixed in 334bb7ec (record: the queue's reviews/agent-control-git-files/fixes-verify.md). `ship.run` with `message` and `git.complete-merge` pin a SHA-256 of `git ls-files -s` (dialog row "Staged files: N", `target_changed` on change); a plan decision always writes no-follow, from the panel too; only `git.merge` pins the target branch tip; the ctl executors `write_file_core` and `conflict_resolve_with(.., true)` resolve with `resolve_within_base_strict`. No locked test edited. cargo 3775 passed / 6 ignored, clippy and fmt clean.
- Re-verify of `0d3d81c0..334bb7ec`: PASS, no Important; its one nit (the Migration Plan did not list the panel plan-write change) applied to design.md.
- Verification 15.1-15.4 at 334bb7ec: cargo 3775 passed / 6 ignored, clippy and fmt clean (334bb7ec); tsc clean and vitest 2372 at b3425c03, the last commit that touched TS; comment audit per round; the repo path scan over `cfdb83d0..334bb7ec` finds only tilde-form protected roots in specs and design, no real paths. Code done; 15.5 is the walk.

Ruling: walk nit, external label (2026-12-17). The Claude checklist showed `Feedback from external terminal external: zsh ...`. `plan_tests.rs` and `review_fix_plan_tests.rs` now expect `Feedback from external terminal zsh (pid 4242) via nergal ctl:`; delta spec says `<label>` drops the leading `external: `. Re-locked `plan_tests.rs` (also in browser-agent-tools).

## Frontend review and walk fixes (2026-12-21)

Red f2d733c6 (failed by assertion first), build on top. Checks: tsc clean; pnpm test 300 files, 2659 passed; cargo clippy --all-targets -D warnings clean (known pulldown-cmark manifest warning only); cargo test --lib 4830 passed, 0 failed, 6 ignored; --test and --doc ok; rtk proxy cargo fmt --check clean; openspec validate valid. `work gates f2d733c6 agent-control-git-files`: 6a, 6b, 6c, 6d PASS; 2 PASS (locks unchanged).

Task 16.1 (2026-12-21): checked in the code (project Tooltip, render-prop, side top, no native title); not rendered, because it needs a plan with an agent annotation; the walk sees it if one shows up.

## Close checks 2026-12-21 (Claude, installed deb12)

- 17.5 row C PASS: with a plan review open in a Claude Code session, `plan.approve` showed Plan file (the plan file name), Plan heading (`# Plan walk check`) and an 8-character Plan fingerprint; Escape denied it; `plan.reject` then released the review.
- Rows A, B, D, E, F were covered by the user walks and the earlier checklists (mapping-close-1221 in the work folder).
