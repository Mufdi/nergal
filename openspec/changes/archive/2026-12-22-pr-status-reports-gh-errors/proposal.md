Linear: FRI-719

## Why

When `gh` fails (network, rate limit, expired login), Nergal reports "no pull request". The git panel then drops the PR pill, and agents read a false answer.

## Scope

- A PR status read separates "the branch has no PR" from "`gh` failed".
- The git panel keeps the PR it already showed when `gh` fails.
- **BREAKING** for agents: `get_pr_status`, `pr.status` and `pr.checks` return an error when `gh` fails, instead of "no PR" or no checks.
- A PR that was created is still reported as created, with its number, when the read after it fails.
- The CI checks summary works again. Nergal asks `gh` for a field that does not exist and reads the error as "0 checks".
- The CI badge of the git panel shows only the checks of the PR on screen. The badge never appeared before, so its mix-up between sessions was hidden.

## Non-goals

- `pr.status` keeps its answer for a missing or logged-out `gh` (`gh_available: false`).
- The Ship dialog keeps its behaviour: with an unknown PR status it lets `gh pr create` decide.

## Decisions

- The bug is fixed before the v0.6.0 release (user, 2026-12-22).
- The backend tells the two cases apart, so every reader gets it (issue FRI-719).
- Invariant (user, 2026-12-22): the CI badge shows checks only when the backend confirms it read them for the session and PR number on screen. A late response or one for another PR is ignored. A failed read keeps the last checks of that same PR.
- A repository without a GitHub remote has no PR; that is an answer, not a failure.

## Capabilities

- `nergal-mcp-server` (modified): the answer of `get_pr_status`.
- `agent-control` (modified): the answers of `pr.status`, `pr.checks` and a PR creation.
- `git-panel-v2` (modified): what a failed read does to the panel, and which checks the CI badge shows.

## Risk

risk_tier: critical — it changes the answer of three agent-facing commands, a breaking change by the rubric. The blast radius is small: all three are read-only and an error replaces a wrong answer.
