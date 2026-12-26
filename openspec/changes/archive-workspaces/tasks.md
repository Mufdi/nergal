## 1. Stored state

- [x] 1.1 Test (Red): "An upgraded database shows every workspace", "Archive keeps the workspace data", "Reorder works while a workspace is archived", "Restore keeps the mark of a worktree that waits for its delete" (in Rust, on a real worktree folder)
- [x] 1.2 Add migration 039 (`workspaces.archived_at INTEGER`, nullable) and the database reads (plan, steps 1 and 2)
- [x] 1.3 Add the three commands and their ledger entries (plan, step 4)

## 2. Protected changes

- [x] 2.1 Test (Red): "Delete of an archived workspace is refused", "Adding the folder of an archived workspace fails"
- [x] 2.2 Switch the "read all" readers and add the delete refusal (plan, step 3)

## 3. Agent tools

- [x] 3.1 Test (Red): "The agent directory omits archived sessions", "A message to an archived session is refused"
- [x] 3.2 Test (Red): "A resume request for an archived session is refused", "A worktree request for an archived workspace is refused", "A request made before the archive cannot be approved"
- [x] 3.3 Add the MCP checks (plan, step 5)
- [x] 3.4 Test (Red): "Agent control refuses archived ids"
- [x] 3.5 Add the agent control gate (plan, step 5)

## 4. Search

- [x] 4.1 Test (Red): "Search finds nothing from an archived workspace", "An archived workspace gives no vault to a search"
- [x] 4.2 Deny the transcript folders of archived workspaces and drop an archived active workspace (plan, step 6)

## 5. Archive action

- [x] 5.1 Test (Red): "A workspace without running sessions archives at once", "Running sessions ask first", "Cancel keeps the workspace and its sessions"
- [x] 5.2 Test (Red): "Confirm closes the sessions of the workspace", "A session that starts during the dialog closes too", "A failed archive closes nothing"
- [x] 5.3 Add the store and the sidebar button (plan, steps 7 and 9)

## 6. Archived section

- [x] 6.1 Test (Red): "The section starts collapsed", "No archived workspace, no section", "Restore brings the workspace back"
- [x] 6.2 Test (Red): "A failed restore keeps the workspace archived", and the window half of "Restore keeps the mark of a worktree that waits for its delete"
- [x] 6.3 Add the section component and mount it (plan, steps 8 and 9)

## 7. Review fixes

- [x] 7.1 Test (Red): "A restart with the archived folder missing keeps the worktree links", "A restored workspace goes last"
- [x] 7.2 Test (Red): "Search hides an archived transcript whose worktree link is gone", "Adding a folder inside an archived worktree fails"
- [x] 7.3 Test (Red): "A session with only a live shell counts as running", "A failed load of the archived list is reported"
- [x] 7.4 Fix the seven review findings (plan, step 10)
- [x] 7.5 Test (Red): "Agent control hides the messages of an archived session", "Agent control cannot change the messages of an archived session", "Agent control gives no vault of an archived workspace"
- [x] 7.6 Test (Red): "A session that is created during the archive is refused", "A folder that a visible session shares keeps its own transcripts", "Adding the folder of an archived session without its link fails"
- [x] 7.7 Fix the security findings (plan, step 11)

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check` (in this batch, through the worktree cargo wrapper)
- [x] 8.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.3 Walk W1 (isolated profile): archive a workspace with a running agent, restore it, and resume the session in the same conversation
- [ ] 8.4 Walk W2: the archive button and the "Archived" section look right at minimum sidebar width, and arrows plus Enter restore
- [ ] 8.5 Walk W3: restart the app with one archived workspace: it stays archived and no tab of it returns
