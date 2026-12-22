## ADDED Requirements

### Requirement: pr.status reports a gh failure

When `gh` is installed and logged in, `pr.status` SHALL answer `pr: null` only when the session branch has no pull request. `pr.checks` for a session SHALL answer `checks: null` only when the session branch has no open pull request, and otherwise its `checks` SHALL also hold the `pr_number` they were read for. In both commands a failure of the PR read, and in both forms of `pr.checks` a failure of the checks read, SHALL be the error reason `failed` with the `gh` message, except a read that timed out, which SHALL keep the reason `command_timeout`. `pr.create` and the PR step of `ship.run` SHALL report success when `gh pr create` succeeded, also when the PR read after it fails; the result then holds the URL that `gh pr create` printed and the PR number at the end of that URL. A requested auto-merge SHALL then run for that number. A PR read that returns another number than the printed URL SHALL be discarded, because `gh` reads a branch named `123` as PR 123.

#### Scenario: pr.status fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr view` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.status`
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`

#### Scenario: A created PR survives a failed read

- **GIVEN** `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, and `gh pr view` exits 1 with `HTTP 502: Bad Gateway`
- **WHEN** a PR is created for the session branch
- **THEN** the result SHALL be a success with the URL `https://github.com/o/r/pull/12`, the number 12 and the state `OPEN`

#### Scenario: Auto-merge runs after a failed read

- **GIVEN** `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, `gh pr view` exits 1, and auto-merge was requested
- **WHEN** the session branch is shipped
- **THEN** auto-merge SHALL be requested for PR 12 and the `auto-merge` stage SHALL be emitted

#### Scenario: A numeric branch name does not select another pull request

- **GIVEN** the session branch is named `123`, `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, `gh pr view` answers PR 123, and auto-merge was requested
- **WHEN** the session branch is shipped
- **THEN** the result SHALL hold the number 12, and auto-merge SHALL be requested for PR 12 and not for PR 123

#### Scenario: Session checks name their PR

- **GIVEN** the session branch has the open PR 12 with two passing checks
- **WHEN** an agent runs `pr.checks` for its session
- **THEN** `checks` SHALL hold `pr_number: 12`, `passing: 2` and `total: 2`

#### Scenario: pr.checks for a PR number fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr checks` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.checks` with `workspace_id=W` and `pr_number=12`
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`

#### Scenario: pr.checks fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr view` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.checks` for its session
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`
