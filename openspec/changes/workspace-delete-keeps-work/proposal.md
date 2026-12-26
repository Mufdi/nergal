Linear: FRI-723

## Why

Deleting a workspace destroys work without a check. It removes every worktree by force and deletes every branch, also when the commits exist nowhere else. The dialog does not say so, and a stray Enter confirms it.

## Scope

- Deleting a workspace treats each branch with the rule that session delete already uses.
- The dialog names the worktrees that would lose work and the branches that would be deleted.
- Enter does not confirm the dialog when work would be lost.
- The deletion checks each worktree again just before it removes it. A worktree with work the dialog did not name stays.
- The sidebar shows that the check is running, and a key typed before the dialog shows does not confirm it.
- A `D` pressed over a sidebar row never reaches another panel, where it could drop a stash.
- Agent control follows the same rule. Its dialog names the same items, and free mode accepts no loss.
- The restore command of each deleted branch reaches the user, also when part of the workspace is kept.

## Non-goals

- Session delete keeps its dialog and its behavior. It still discards uncommitted changes without a warning.
- The cleanup after a merge keeps its own branch deletion.
- Nergal takes no copy of uncommitted changes.
- The check does not see files that git ignores, such as `.env`. They go with the worktree, as today.
- The check does not see files the user marked with `skip-worktree` or `assume-unchanged`, or that `core.ignoreStat` marked. Git reports no change in them.
- The check does not see commits that exist only in a submodule emptied with `git submodule deinit`. An empty submodule folder counts as no work.

## Decisions

Settled by the user in the issue:

- **One branch rule.** Workspace delete reuses the session rule and its restore record, so the two cannot drift apart.
- **The dialog names the loss.** The user must see which worktrees and branches are affected before they accept.
- **Enter is not enough.** A stray Enter deleted a real workspace.

Chosen in planning, as the option that keeps more data; the user can overrule them:

- **Uncommitted changes go only when the dialog named their worktree.** This matches session delete after an explicit warning.
- **New work after the dialog keeps the worktree, its session and the workspace.** The Undo window lasts 7 seconds, and an agent can write during it.
- **Commits on no branch count as work that would be lost.** An unfinished rebase leaves such commits, and only the worktree holds them.
- **Work inside a submodule counts too.** Git deletes the submodule's own repository with the worktree, with its unpublished commits. Files in a submodule folder that git cannot read count as work.
- **Free mode accepts no loss.** Nobody read a dialog, so a worktree with uncommitted work stays.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-continuity`: it owns the branch rule of session delete. The change adds workspace delete to it.
- `worktree-removal`: adds the second check, the dialog content and the Enter rule.
- `agent-control`: adds what `workspace.delete` shows and what an approval accepts.

## Risk

risk_tier: critical — the change decides when uncommitted work and branches are destroyed, and a mistake is irreversible data loss. It also changes what an agent can delete without a dialog.
