## 1. PR status read

- [x] 1.1 Test (Red): "A branch without a PR answers has_pr false", "A repository without a GitHub remote has no PR", "A gh failure is an error"
- [x] 1.2 Test (Red): "A gh that does not start is an error", "An unreadable gh answer is an error"
- [x] 1.3 Return an error from the PR status read unless `gh` reports no pull request or no GitHub remote

## 2. Creation

- [x] 2.1 Test (Red): "A created PR survives a failed read", "Auto-merge runs after a failed read"
- [x] 2.2 Keep the created PR, with the number from its URL, when the read after it fails

## 3. Checks and agent answers

- [x] 3.1 Test (Red): "Checks are counted by result", "A pull request without checks has a total of 0", "A failed checks read is an error"
- [x] 3.2 Read the check results from the `bucket` field and report `gh` failures
- [x] 3.3 Test (Red): "pr.status fails when gh fails", "pr.checks fails when gh fails", "pr.checks for a PR number fails when gh fails"
- [x] 3.4 Pass a checks failure on in the workspace form of `pr.checks` and in the PR viewer's read
- [x] 3.5 State the error contract in the `get_pr_status` tool description

## 4. Git panel

- [x] 4.1 Test (Red): "A gh failure without a signature keeps the pill", "A branch without a PR clears the pill" (may pass today; they pin the contract the panel relies on)
- [x] 4.2 Test (Red): "A failed fetch keeps the pill and retries", "A new pull request appears", "The pull request merges or closes", "Repeated updates without a change", "A change while the panel showed another session", "Ship caches its PR without waiting for the status line", "The worktree branch differs from Claude Code's branch", "No overlapping fetches", "Out-of-order responses", "Fallback poll", "GitLab merge requests do not drive refreshes" (existing tests, unchanged)

## 5. CI badge

- [x] 5.1 Test (Red): "Checks of another session are not shown", "A late checks response does not cross sessions", "A failed checks read keeps the badge of the same PR"
- [x] 5.2 Test (Red): "Checks of another PR of the same session are ignored", "Session checks name their PR", "The badge leaves with its PR", "A merged PR has no badge"
- [x] 5.3 Return the PR number with the checks
- [x] 5.4 Test (Red): "Passing state", "Failing state", "Pending state", "Indicator hidden when no PR"
- [x] 5.5 Bind the CI badge to the session and PR its checks were read for

## 6. Review fixes

- [x] 6.1 Test (Red): "A read without an open PR removes the badge", "An older checks response does not replace a newer one", "A numeric branch name does not select another pull request"
- [x] 6.2 Remove a session's stored checks when a read finds no open PR, and drop a response older than the last answered one
- [x] 6.3 Keep the number of the printed URL when the PR read returns another one
- [x] 6.4 Return the checks from the shared core without an option that is never empty, and limit its comment to what it returns

## 7. Verification

- [x] 7.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo fmt --check`
- [x] 7.2 `npx tsc --noEmit`, `pnpm test`, `pnpm build`
- [ ] 7.3 Walk on the rendered app: a session with an open PR shows its CI badge, and switching to another session never shows it there
