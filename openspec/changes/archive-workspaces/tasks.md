## 1. Stored state

- [ ] 1.1 Test (Red): "An upgraded database shows every workspace", "Archive keeps the workspace data", "Reorder works while a workspace is archived", "Restore keeps the mark of a worktree that waits for its delete" (in Rust, on a real worktree folder)
- [ ] 1.2 Add migration 039 (`workspaces.archived_at INTEGER`, nullable) and the database reads (plan, steps 1 and 2)
- [ ] 1.3 Add the three commands and their ledger entries (plan, step 4)

## 2. Protected changes

- [ ] 2.1 Test (Red): "Delete of an archived workspace is refused", "Adding the folder of an archived workspace fails"
- [ ] 2.2 Switch the "read all" readers and add the delete refusal (plan, step 3)

## 3. Agent tools

- [ ] 3.1 Test (Red): "The agent directory omits archived sessions", "A message to an archived session is refused"
- [ ] 3.2 Test (Red): "A resume request for an archived session is refused", "A worktree request for an archived workspace is refused", "A request made before the archive cannot be approved"
- [ ] 3.3 Add the MCP checks (plan, step 5)
- [ ] 3.4 Test (Red): "Agent control refuses archived ids"
- [ ] 3.5 Add the agent control gate (plan, step 5)

## 4. Search

- [ ] 4.1 Test (Red): "Search finds nothing from an archived workspace", "An archived workspace gives no vault to a search"
- [ ] 4.2 Deny the transcript folders of archived workspaces and drop an archived active workspace (plan, step 6)

## 5. Archive action

- [ ] 5.1 Test (Red): "A workspace without running sessions archives at once", "Running sessions ask first", "Cancel keeps the workspace and its sessions"
- [ ] 5.2 Test (Red): "Confirm closes the sessions of the workspace", "A session that starts during the dialog closes too", "A failed archive closes nothing"
- [ ] 5.3 Add the store and the sidebar button (plan, steps 7 and 9)

## 6. Archived section

- [ ] 6.1 Test (Red): "The section starts collapsed", "No archived workspace, no section", "Restore brings the workspace back"
- [ ] 6.2 Test (Red): "A failed restore keeps the workspace archived", and the window half of "Restore keeps the mark of a worktree that waits for its delete"
- [ ] 6.3 Add the section component and mount it (plan, steps 8 and 9)

## 7. Verification

- [ ] 7.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check` (in this batch, through the worktree cargo wrapper)
- [ ] 7.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 7.3 Walk W1 (isolated profile): archive a workspace with a running agent, restore it, and resume the session in the same conversation
- [ ] 7.4 Walk W2: the archive button and the "Archived" section look right at minimum sidebar width, and arrows plus Enter restore
- [ ] 7.5 Walk W3: restart the app with one archived workspace: it stays archived and no tab of it returns
