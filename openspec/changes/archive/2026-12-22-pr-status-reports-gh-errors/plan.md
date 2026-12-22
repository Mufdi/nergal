# Plan: pr-status-reports-gh-errors

## Decisions

- **Match the texts of `gh`.** Four of them mean an answer, not a failure: `no pull requests found`, `no git remotes found`, `none of the git remotes configured for this repository point to a known GitHub host`, and, for the checks, `no checks reported on the`. All four were observed with `gh` 2.108.0 on 2026-12-22, the last one with `--json state,bucket`. A GitHub Enterprise host without a login may give the third text; it then reads as "no PR", as today. Alternative: `gh pr list --head`, which answers an empty list. It lost because it drops merged and closed PRs unless asked for and picks differently between several PRs of one branch.

## Verified codebase facts

- `pr_status` maps a spawn failure and every non-zero exit to "no PR": `src-tauri/src/worktree.rs:1470`. A timeout is already an error. An unparseable answer becomes number 0 and then "no PR".
- `create_pr` reads the PR back with `?`, so a new error there would report a created PR as failed: `src-tauri/src/worktree.rs:1546`.
- `gh` 2.108.0, observed 2026-12-22: a branch without a PR gives exit 1 and stderr `no pull requests found for branch "<b>"`; a bad token gives exit 1 and `HTTP 401: Bad credentials`; no remote gives `no git remotes found`; a GitLab remote gives `none of the git remotes configured for this repository point to a known GitHub host`. The text is not localized.
- `gh pr checks --json state,conclusion` exits 1 with `Unknown JSON field: "conclusion"`, observed the same day; `bucket` exists. `pr_checks` reads that as zero checks: `src-tauri/src/worktree.rs:1697`.
- The ship core skips auto-merge when the number is 0: `src-tauri/src/commands/ship_pr.rs:594`.
- `retag_read` maps a read error with `timed out` to `command_timeout`, and a test pins it: `src-tauri/src/ctl/commands/git_files/util.rs:275`, `src-tauri/src/ctl/commands/round2_fix_tests.rs:48`. Neither changes.
- The workspace form of `pr.checks` and the PR viewer share `pr_checks_core`, which turns a failure into `None`, and its doc comment says so: `src-tauri/src/commands/ship_pr.rs:133`, `src-tauri/src/commands/ship_pr.rs:145`. The viewer already clears its pill on a rejected call: `src/components/git/PrViewer.tsx:392`.
- The panel holds the checks in one component state, without a session or PR: `src/components/git/GitPanel.tsx:75`, `src/components/git/GitPanel.tsx:252`. The panel has no key per session: `src/components/layout/RightPanel.tsx:584`.
- The poll sends only the session; the backend finds the PR from the branch, and `PrChecks` holds four counts: `src-tauri/src/commands/ship_pr.rs:457`, `src-tauri/src/worktree.rs:1689`, `src/stores/git.ts:23`. The panel also writes a store map with one slot per session: `src/components/git/GitPanel.tsx:259`.
- The tool's `checks: null` after a failed checks read already follows from the `.ok()` above; it needs no change and no injected program.
- The MCP tool has no `gh` deadline; its 20 s wrapper answers `tracker tool timed out`: `src-tauri/src/mcp/mod.rs:349`. The tool drops a checks error with `.ok()`: `src-tauri/src/mcp/tracker.rs:354`.
- A session-scoped `pr.checks` uses the same core as the panel poll: `src-tauri/src/ctl/commands/git_files/ship.rs:209`.
- The MCP tool passes the error on with `?`: `src-tauri/src/mcp/tracker.rs:349`. Its description: `src-tauri/src/mcp/mod.rs:590`.
- `pr.status` answers for a missing or logged-out `gh` before the PR read: `src-tauri/src/ctl/commands/git_files/ship.rs:132`.
- The panel store already keeps the previous PR on a rejected call: `src/stores/git.ts:206`. It needs no code change.
- The Ship dialog turns an error into "unknown": `src/components/git/ShipDialog.tsx:166`.

## Execution order

1. `pr_status` in `worktree.rs`. Risk: `poll_pr_checks` now fails where it answered "no checks" (`src-tauri/src/commands/ship_pr.rs:464`); the git panel swallows it (`src/components/git/GitPanel.tsx:261`).
2. `create_pr` read-back, with the number parsed from the printed URL. Risk: a URL without a trailing number keeps 0, as today.
3. `pr_checks` with the `bucket` field. Risk: `gh` exits non-zero with valid JSON when a check fails, so JSON on stdout wins over the exit code.
4. `pr_checks_core` passes the error on; its doc comment changes with it.
5. `GitPanel`: `PrChecks` gains the PR number the backend read. The field also reaches `pr.checks` and the `checks` of `get_pr_status`; it is additive. The frontend stores each response under its session and the PR number it reports, and the badge reads only the entry of the session and PR on screen. So a late or foreign response lands in its own entry, and a pill that moves to another PR finds no entry until a read for that PR succeeds. The badge also needs the PR on screen to be OPEN, whatever is stored; today the component state gives that by being cleared (`src/components/git/GitPanel.tsx:255`). The component state is removed. The entries live in the existing session-keyed map, with the PR number as an inner key, so pruning by session still works; `activePrChecksAtom` has no consumer and goes away (`src/stores/git.ts:82`). A `null` response (no open PR) removes the entries of its session; a rejected one keeps them. The tests mount the panel and resolve the reads out of order.
6. MCP tool description.
