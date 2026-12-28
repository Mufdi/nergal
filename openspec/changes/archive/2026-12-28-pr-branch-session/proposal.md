Linear: FRI-762

## Why

"Apply with Agent" is disabled when no session has the pull request branch checked out. The PR viewer gives no way to fix that, for example after a temporary worktree was deleted.

## Scope

- With no owner session, the PR viewer shows "Open session on branch" next to "Apply with Agent".
- The button creates a worktree on the PR branch and fetches the branch first. It opens the session and makes it active.
- A branch that is already checked out leads to its session, or to an explanation.
- A branch that changes agent configuration or git hooks asks before it is checked out.
- A failed open leaves the repository and the sessions as they were.
- A deleted worktree folder does not count as a checkout or as an owner session.
- From the PR full view, a successful open closes the full view and shows the PR in the right panel. Saved annotations and the open draft stay.
- A branch outside `nergal/` is never deleted by session delete, workspace delete or cleanup after a merge.

## Non-goals

- Pull requests from forks: the button explains how to check them out by hand.
- The owner match of "Apply with Agent" for fork pull requests does not change.
- A choice of agent: the new session runs Claude Code, like "Open session" in the Branches list.
- Agent control gets no new command.
- The delivery of the prompt does not change. It does not wait for the agent to be ready.

## Decisions

Settled by the user in the issue:

- **The button sits next to "Apply with Agent".** The user finds the fix where the problem shows.
- **The branch is fetched when it is not local.** The motivating case has no local worktree.
- **"Apply with Agent" becomes enabled without reloading the panel.** The open and the apply are one task.
- **No second worktree for a checked-out branch.** The button goes to its session or explains the conflict.

Chosen in planning, as the option that loses nothing; the user can overrule them:

- **Forks are refused.** A branch of the same name in this repository can be unrelated work.
- **The head commit of the pull request must be on the fetched branch.** `origin` and GitHub can name different repositories.
- **A full view closes before the session changes.** No session is switched behind it.
- **A session with a deleted folder is not touched.** The message asks the user to delete it.
- **A local branch that is only behind is fast-forwarded; a diverged one is refused.** No commit is lost, and no unrelated branch is checked out.
- **Files that run on their own are confirmed first.** Git hooks and the agent's configuration come from the branch and run without another question. Added after the security review.
- **Nergal keeps branches outside `nergal/`.** The user created them, and cleanup after a merge deletes branches by force.

## Capabilities

### New Capabilities

- `pr-branch-session`: opening a session on a pull request branch, and keeping that branch.

### Modified Capabilities

None. `git-panel-v2` and `local-branches` keep their requirements.

## Risk

risk_tier: critical — a branch name from a remote service reaches git. The change writes branch refs and branch configuration, and it guards paths that delete branches.
