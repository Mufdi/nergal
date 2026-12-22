## ADDED Requirements

### Requirement: Agent control runs the ship flow through the same cores

The ctl commands `git.push`, `ship.run`, `pr.create`, `pr.merge`, `pr.auto-merge`, `git.merge`, `git.complete-merge` and `session.cleanup-merged` SHALL call the same backend functions as the Tauri commands `git_push`, `git_ship`, `create_pr`, `gh_pr_merge`, `enable_pr_auto_merge`, `merge_session`, `complete_pending_merge` and `cleanup_merged_session`. The Tauri command SHALL be a thin wrapper over a core that takes no `tauri::State`. A fix to the ship flow SHALL therefore reach both entry points. `ship.run` SHALL emit `ship:progress` with `{session_id, stage, ok}` for each stage, and SHALL emit the `auto-merge` stage when auto-merge was requested, exactly as `git_ship` does.

#### Scenario: Ctl and dialog resolve the same base branch

- **GIVEN** a repository whose branches are `master` and `nergal/a-1` (no `main`)
- **WHEN** `pr.create` runs through ctl, and `create_pr` runs through the webview, for the same session
- **THEN** both SHALL open the PR against `master`

#### Scenario: Target branch override in ship

- **WHEN** `ship.run target_branch=develop pr_title="t" pr_body="b"` runs
- **THEN** the PR SHALL be created against `develop`, as the target picker of the ship dialog does

#### Scenario: Auto-merge stage

- **GIVEN** `ship.run auto_merge=true` creates PR number 12
- **WHEN** the stages finish
- **THEN** `ship:progress` SHALL be emitted last with `stage: "auto-merge"`

#### Scenario: The executor passes the core's failure through

- **GIVEN** `git push` fails with `rejected`
- **WHEN** the push core runs and the ctl executor reports it
- **THEN** the core error and the ctl error message SHALL both hold the text `git push failed:` followed by the git message
