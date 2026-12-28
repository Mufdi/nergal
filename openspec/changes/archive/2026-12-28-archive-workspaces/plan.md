# Plan: archive-workspaces

## Decisions

- **The default read hides.** `get_workspaces` returns only visible workspaces. Every reader that does not change then fails closed. Alternative: an `archived` field on `Workspace` that each reader filters. It lost: one forgotten reader leaks, and every Rust and TypeScript fixture changes.
- **One gate for agent control.** A check on `session_id` and `workspace_id` runs in the call path. Alternative: a filter in each command. It lost: about 20 lookups, and a new command forgets it.
- **`find_session` and `workspace_repo_path` stay unfiltered.** The session log after a close needs both. Entry points ask `session_archived` or `workspace_archived` instead.
- **Transcript search uses the denied folders.** Alternative: a new exclude field in the search context. It lost: it adds a second mechanism.
- **Restore is one backend call that returns the workspace.** It updates and reads in one transaction. Alternative: save, then read the list. It lost: a failed read would leave the workspace in neither list.
- **The window closes the sessions.** It owns the terminals, tabs and panes. The database write comes first, so a failure closes nothing.

```mermaid
flowchart TD
  A[Archive action] --> B{Running sessions?}
  B -- yes --> C{Dialog}
  C -- Cancel --> X[Nothing changes]
  B -- no --> D[Save archived_at]
  C -- Archive --> D
  D -- error --> E[Error toast]
  D -- ok --> F[Close terminals, tabs, panes]
  F --> G[Archived section]
```

## Verified codebase facts

Paths are relative to `src-tauri/src/` unless they start with `src/`.

Schema and reads:

- Migrations are listed in `migrate()`; the last is 038 (`db/mod.rs:271-311`). A test asserts version 38 (`db/mod.rs:900-908`).
- `get_workspaces` is the only query that lists workspaces (`db/workspaces.rs:15-77`).
- `find_session` reads one session by id (`db/sessions.rs:47-49`). `workspace_repo_path` reads one path (`db/workspaces.rs:114-125`).

Readers of workspaces and sessions, with their behaviour for an archived workspace:

| Reader | Behaviour | Change |
|---|---|---|
| Window list, palette, tabs, settings, layout restore (`commands/workspaces_sessions.rs:357-370`, `src/stores/layoutPersistence.ts:169-200`) | hidden | none |
| Agent directory and `search_sessions` (`mcp/directory.rs:118-240`, `mcp/messaging.rs:699`) | hidden | none |
| `workspace.*`, `session.list`, reorder (`ctl/commands/workspace.rs:15-32`, `:150-152`, `ctl/commands/session.rs:41`) | hidden | none |
| Other ctl commands by `session_id` or `workspace_id` | unknown id | gate |
| `send_to_session` (`mcp/messaging.rs:449-462`) | unknown id | add check |
| Resume and worktree requests (`mcp/worktree_sessions.rs:632`, `:725`) | unknown id | add check |
| Approval of a pending request (`mcp/worktree_sessions.rs:1355-1360`, `:1530-1540`) | fails | add check |
| `create_workspace_core` (`commands/workspaces_sessions.rs:145-165`) | refuses the folder | read all |
| Delete `gather` (`commands/workspace_delete.rs:60-80`) | refuses | add check |
| Delete preview (`commands/workspace_delete.rs:315-325`) | "workspace not found" | none |
| File and transcript search (`commands/files.rs:895-975`, `ctl/commands/git_files/search.rs:41`) | hidden | deny transcript folders |
| Startup plan watcher (`lib.rs:1190-1215`) | watched | read all, so a restore needs no new watch |
| Exit: compose stop (`lib.rs:1336-1343`) | stopped | read all |
| Exit: session logs (`lib.rs:1377-1385`) | skipped; the close already wrote them | none |
| Obsidian vault donor (`commands/obsidian.rs:135`, `:179`) | still gives its vault | read all |
| Obsidian checks by id (`ctl/commands/integrations/obsidian.rs:90`, `:688`, `commands/obsidian.rs:221`) | unknown | none |
| Thread summary backend (`mcp/summary/thread.rs:219-228`) | not found | none |
| Startup worktree reconcile (`db/sessions.rs:201`) | hidden | skip archived; a disk that is not connected must not reset their links |
| Duplicate checks (`db/sessions.rs:189`, `linear/mod.rs:701`, `clickup/mod.rs:960`, `mcp/worktree_sessions.rs:1421`) | included | none; they must see every session |
| Thread pruning, pinned note watcher (`db/cross_session.rs:259`, `db/panels_misc.rs:40`) | included | none |
| Trackers bound to a session, post-session runner, hooks, PTY, git commands by session id | work by id | none; the sessions are closed |

Delete:

- `gather` returns an empty set for an unknown workspace (`commands/workspace_delete.rs:64-77`). `delete_rows` then deletes the rows (`:222-227`). An archived workspace that is only filtered would lose its rows and keep its worktrees.

Agent control:

- `run_call` validates, authorizes and then runs the precheck (`ctl/mod.rs:420-470`). The gate goes before the precheck, so no dialog names an archived workspace.
- Most commands take `session_id`, `workspace_id` or `request_id` as target (`ctl/registry_args.rs:48-147`). Two others name one: `search.global` takes `active_workspace_id` (`ctl/commands/git_files/rows.rs:783`), and `crosssession.send` takes `to` (`ctl/commands/integrations/rows.rs:412`), which goes through `send_to_session`.
- `build_search_context` takes the vault from the config of `active_workspace_id`, outside the loop over `get_workspaces` (`commands/files.rs:936-940`). An unknown id has no config and gets the defaults.
- For an unknown id, `session.list` returns an empty list (`ctl/commands/session.rs:42-47`) and a session creation answers `invalid_workspace` (`ctl/commands/session.rs:122-143`). For the `session_id` and `workspace_id` arguments the gate gives one answer in every command instead. `search.global` and `crosssession.send` keep their unknown-id answers.
- The unknown-id errors are in `ctl/commands/common.rs:30-58`.
- Each Tauri command needs one ledger entry in `ctl/coverage.rs` (`ctl/coverage_tests.rs:12-27`).

Search:

- Hits under a denied root are dropped, and both walkers prune it (`search/mod.rs:99-110`, `:314`, `:353`). The paths must be canonical.
- `project_dir_name` gives the Claude folder name of a working folder (`agents/claude_code/conversation.rs:18-23`).
- `SessionTranscripts` searches the whole transcripts folder (`search/mod.rs:201-205`).

Window:

- The database read leaves `agent_capabilities` and `worktree_pending_delete` empty (`db/workspaces.rs:52-53`). `fill_runtime_fields` sets them on every path that hands a workspace to the window (`commands/workspaces_sessions.rs:365-372`).
- `cross_session_live_sessions` returns the ids with a live terminal (`mcp/messaging.rs:1139-1141`).
- `terminalService.destroy` drops the terminals and calls `kill_session_pty` (`src/components/terminal/terminalService.ts:916-930`).
- The delete finalize shows the cleanup order: copy file edits, destroy, prune session state, prune conflicts (`src/stores/pendingDeletes.ts:364-373`). Pending closes, tabs and panes are cleared at `:328-333`.
- A new terminal reopens pruned session state (`src/components/terminal/terminalService.ts:868`).
- `confirm` takes `enterConfirms: false` (`src/lib/confirm.ts:21-26`). `body` is HTML, so names go through `escapeHtml` (`:9-11`).
- The workspace row and its remove button are in `WorkspacesView` (`src/components/layout/Sidebar.tsx:524`, `:715-815`). Sidebar keys walk `[data-nav-item]` and click on Enter (`:229-290`). Drag reorder reads `data-workspace-id` (`:588-594`).
- The add-workspace error toast shows the backend message (`src/components/layout/useSidebarController.ts:238-246`).

## Execution order

1. `src-tauri/migrations/039_workspace_archived.sql`: add nullable `workspaces.archived_at INTEGER`. Register it in `migrate()` and update the version test. Risk: low; the column is additive and NULL means visible.
2. New `db/workspace_archive.rs`: `set_workspace_archived`, `get_archived_workspaces`, `get_all_workspaces`, `workspace_archived`, `session_archived`. An unknown id is not archived. In `db/workspaces.rs`, share the row mapping and filter `get_workspaces` on `archived_at IS NULL`.
3. Switch the "read all" readers of the table. Add the delete refusal at the start of `gather`. Risk: critical; the test keeps the worktree and the rows.
4. New `commands/workspace_archive.rs`: async `archive_workspace(workspace_id)`, `restore_workspace(workspace_id)`, which returns the workspace after `fill_runtime_fields` (outside the transaction and the database lock, as `get_workspaces` does), and `get_archived_workspaces`. Register the three in `lib.rs`. Ledger them as `NotAgentFacing`.
5. New `ctl/archived.rs` with the gate; one call in `run_call`. It checks `session_id` and `workspace_id` and answers `unknown_session` or `unknown_workspace`. Add the MCP checks in `mcp/messaging.rs` and `mcp/worktree_sessions.rs`. Reuse the existing unknown-id answers.
6. `build_search_context`: for each archived workspace, deny the transcript folder of its repo path and of each worktree path, for the stored and for the canonical form of each path (old rows can hold a symlink, `commands/workspaces_sessions.rs:140-142`). An archived `active_workspace_id` counts as none, so it gives no vault and no OpenSpec folder.
7. New `src/stores/workspaceArchive.ts`: archived list, archive, restore. Archive reads the live ids; if that read fails, it stops with the error toast. It saves, then closes the sessions that the workspace has in the store at that moment, not those of the click: sessions can start while the dialog is open. Restore inserts the workspace that the call returns; a full reload would bring back a workspace that waits for its delete. A failed restore shows an error toast and changes no list.
8. New `src/components/layout/ArchivedWorkspaces.tsx`: header "Archived (n)" and one button per row, "Restore <name>". Both carry `data-nav-item`; rows do not carry `data-workspace-id`.
9. `Sidebar.tsx`: an archive button beside the remove button, and the section after the rows.
10. Review fixes. The startup reconcile reads no archived session. `build_search_context` also denies the recorded transcript of each archived session, which needs no worktree link. Restore sets the highest `sort_order`. `create_workspace_core` refuses a folder inside an archived worktree. Archive counts live shells (`list_aux_shells`) as running. A failed load of the archived list raises a toast, and the message panel still names archived sessions.
11. Security fixes. `crosssession.*` in the ctl layer drops every thread with an archived participant; the shared cores that the window uses do not change. The denial of a recorded transcript covers its folder, unless a visible session uses that folder too; then it covers the file and its subagent folder. `create_session` refuses an archived workspace, so every caller rolls its worktree back. `pre_bootstrap_core` takes the workspaces that can lend a vault: all for the window, the visible ones for ctl. `create_workspace_core` also refuses the worktrees root of an archived repository.

Overlaps at merge. All are small additions; new logic sits in new files.

- fri-723: `workspace_delete.rs` (one check in `gather`; do not depend on the rest), `Sidebar.tsx`, `lib.rs`, `coverage.rs`, `ctl/mod.rs`, `commands/mod.rs`.
- picker-context: `Sidebar.tsx`, `lib.rs`, `workspaces_sessions.rs`.
- fri-756: `coverage.rs`. ctl-notices: `ctl/mod.rs`.
- No other open branch adds a migration (each ends at 038). Re-check the number before merge.
