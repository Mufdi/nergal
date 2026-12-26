Linear: FRI-771

## Why

The only way to remove a workspace from the sidebar is to delete it. Delete removes worktrees and branches. A paused project stays in the sidebar or is lost.

## Scope

- A sidebar action archives a workspace.
- With running sessions, a dialog warns. On confirm, the sessions close.
- A collapsed "Archived" section at the end of the sidebar lists and restores archived workspaces.
- Searches and other agents do not see an archived workspace.
- Adding the folder of an archived workspace fails with a message that names the "Archived" section.
- Delete of an archived workspace is refused.

## Non-goals

- No agent control command and no MCP tool archives or restores.
- No keyboard shortcut.
- The collapsed icon sidebar does not list archived workspaces.
- Cross-session threads that already include an archived session keep their history.
- Undo of a session delete within its grace time, after its workspace was archived in the same seconds, can bring back a tab of that session.
- A pending worktree request stays listed until it ends. Its approval fails.

## Decisions

Settled by the user:

- **Archiving only hides.** It keeps sessions, worktrees, branches, pinned notes and config.
- **Running sessions close after a warning.** The user can resume them after a restore.
- **A collapsed "Archived" section lists and restores.** It sits at the end of the sidebar.
- **Hidden until restored.** Searches and other agents do not see an archived workspace.

Chosen in planning; the user can overrule them:

- **Enter does not confirm the warning.** A stray Enter must not close running agents.
- **No dialog without running sessions.** The archive is reversible.
- **Adding the folder does not restore.** An agent can add a folder, and must not undo an archive.
- **Delete needs a restore first.** The delete dialog and its checks work on visible workspaces.

## Capabilities

### New Capabilities

- `workspace-archive`: archive, restore, and what stays hidden.

### Modified Capabilities

None. `session-directory`, `agent-control` and `global-search-engine` in `openspec/specs/` describe visible workspaces. The new spec states the exception.

## Risk

risk_tier: critical — the change migrates the database schema. A wrong filter can also delete the rows of an archived workspace and leave its worktrees on disk.
