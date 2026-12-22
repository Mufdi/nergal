## ADDED Requirements

### Requirement: get_pr_status separates a missing PR from a gh failure

`get_pr_status` SHALL answer `has_pr: false` only when `gh` reports that the branch has no pull request, or that the repository has no GitHub remote. Any other failure of the PR read (a program that does not start, a non-zero exit with another message, or an answer that is not a pull request) SHALL be a JSON-RPC error whose message holds the text `gh pr view`. A read cut by the tool timeout keeps the timeout error of that limit. A failed read of the CI checks SHALL NOT fail the tool: `checks` SHALL then be `null`. The tool description SHALL state this.

#### Scenario: A branch without a PR answers has_pr false

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `no pull requests found for branch "feat-x"`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be "no PR", not an error

#### Scenario: A repository without a GitHub remote has no PR

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `no git remotes found`, or with stderr that starts with `none of the git remotes configured for this repository point to a known GitHub host`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be "no PR", not an error

#### Scenario: A gh failure is an error

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `HTTP 401: Bad credentials`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view` and `HTTP 401: Bad credentials`

#### Scenario: A gh that does not start is an error

- **GIVEN** the `gh` program path does not exist
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view`

#### Scenario: An unreadable gh answer is an error

- **GIVEN** `gh pr view feat-x` exits 0 and prints `not json`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view`

### Requirement: The CI checks summary counts what gh reports

The CI checks summary of a pull request SHALL count each check once: `pass` and `skipping` as passing, `fail` and `cancel` as failing, `pending` as pending. A pull request without checks SHALL give a total of 0. A `gh` failure SHALL be an error, not a summary of zeros. Checks that fail or are pending make `gh` exit non-zero; that SHALL NOT count as a `gh` failure.

#### Scenario: Checks are counted by result

- **GIVEN** `gh` reports six checks with the results `pass`, `pass`, `skipping`, `fail`, `cancel` and `pending`, and exits 1
- **WHEN** the checks of the pull request are read
- **THEN** the summary SHALL be 3 passing, 2 failing, 1 pending, total 6

#### Scenario: A pull request without checks has a total of 0

- **GIVEN** `gh pr checks 12` exits 1 with stderr `no checks reported on the 'feat-x' branch`
- **WHEN** the checks of the pull request are read
- **THEN** the summary SHALL be 0 passing, 0 failing, 0 pending, total 0

#### Scenario: A failed checks read is an error

- **GIVEN** `gh pr checks 12` exits 1 with stderr `HTTP 502: Bad Gateway` and prints nothing
- **WHEN** the checks of the pull request are read
- **THEN** the answer SHALL be an error that contains `gh pr checks` and `HTTP 502: Bad Gateway`
