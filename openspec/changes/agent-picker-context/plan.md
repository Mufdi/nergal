# Plan: agent-picker-context

## Decisions

- **Persist default pins in the session INSERT** (lead ruling). Rejected: pinning them from the frontend, which misses deep links, agent control and branch sessions.
- **Store picks with the two store-less commands (`pin_vault_note`, `linear_bind_issue`), before the session opens.** Rejected: the issue's `performBindIssueAction`. It asks for a submitted live delivery, shows a toast that says the brief was submitted, and closes the open issue detail (`src/stores/linear.ts:762-785`). Rejected: `pinNoteAtom`, which opens a tab in whichever session is active and re-injects (`src/stores/pinnedNotes.ts:74-87`). Rejected: paste after launch, which races the agent start.
- **Patch the returned session object** (`pinned_note_paths`, `active_linear_issue_id`) before placement. Rejected: writing the runtime maps. The row already seeds them (`src/stores/linear.ts:597-603`).
- **Append the context rows after the add-shell row.** Rejected: a section above launch options, which shifts every index.
- **One stored-session hook for the watch refresh**, called inside both session cores. The cores receive only the database, so they cannot reach the watcher state. Their signatures are pinned by hash-locked tests (`workspaces_sessions_core_tests.rs`). Rejected: a new core parameter, which breaks those tests. Rejected: a refresh in each caller, which a new caller can forget.
- **Filter offers in the frontend listener** with the live set it already holds. Rejected: filtering in the watcher thread, which needs a running app to test.
- **Context rows are current by identity** (notes or issue), and their positions are computed from the rows rendered. Rejected: a stored number, which a late row or a new environment shell shifts.
- **Codex first turn is accepted.** Rejected: withholding the preamble, which needs an adapter change and leaves Codex without the context.
- **Reuse the settings note picker** (`VaultNoteChipInput`). Rejected: the right-panel vault finder, which is bound to the active session and workspace (`src/components/obsidian/VaultNoteFinder.tsx:49-57`). The issue search has no reusable component; follow the filter of `LinearDuplicateOfPicker` over `linearIssuesAtom`.

```mermaid
flowchart LR
  A[Picker commit] --> B[create_session stores default pins]
  B --> C[pin each note, then bind issue]
  C --> D[open session]
  D --> E[PTY spawn injects pins and issue]
  C -. any failure .-> F[one notice] --> D
```

## Verified codebase facts

Default pins:

- `create_session_core` reads the defaults and puts them on the struct (`src-tauri/src/commands/workspaces_sessions.rs:252-257`, `:619`). The INSERT has no `pinned_note_paths` column (`src-tauri/src/db/sessions.rs:8`). The spawn reads the row (`src-tauri/src/pty.rs:2131-2132`), so defaults are lost today.
- Promises: settings copy (`src/components/settings/SettingsPanel.tsx:781`), `CHANGELOG.md:70`, and `openspec/specs/agent-control/spec.md:3006` ("a new session pins it").
- The same INSERT serves branch sessions (`src-tauri/src/commands/branches.rs:232`, `:300-313`). Issue spawns build an empty list (`src-tauri/src/linear/mod.rs:685`).
- The hot-reload watcher rebuilds at startup (`src-tauri/src/lib.rs:1286-1296`) and on pin or unpin (`src-tauri/src/commands/obsidian.rs:370-379`, `:421`), not on creation.
- `rebuild` returns early when the set of paths is unchanged (`src-tauri/src/obsidian/pinned_notes_watcher.rs:146-156`). The path-to-sessions map is built only in `spawn` (`:45-64`), so a new session on a shared path is never reported.
- Callers of `create_session_core`: `create_session` (`workspaces_sessions.rs:660`) and agent control (`src-tauri/src/ctl/app_host.rs:341`). Callers of `open_branch_session_core`: `open_branch_session` (`branches.rs:436`) and agent control (`src-tauri/src/ctl/app_host.rs:294`). Both cores insert through `create_session` on the database (`workspaces_sessions.rs:282`, `:313`; `branches.rs:232`).
- The watcher emits for every stored session (`pinned_notes_watcher.rs:93-102`, `src-tauri/src/db/panels_misc.rs:38-54`). The listener offers each one without the session name (`src/stores/obsidian.ts:170-195`).
- The live set is the sessions with a live PTY (`src-tauri/src/agents/state.rs:943`). The frontend keeps it in `liveSessionIdsAtom` (`src/stores/sessionColors.ts:69`), loaded at app start and on `session:liveness` (`src/stores/crossSession.ts:176-183`, `:238`, `:283`; `src/App.tsx:287`). Session names are in `sessionNameMapAtom` (`src/stores/workspace.ts:93`).
- Every spawn, resume included, assembles the context again from the files (`src-tauri/src/pty.rs:1947-1950`). Codex drops it on resume (`src-tauri/src/agents/codex/adapter.rs:402-410`).
- `workspaces_sessions_core_tests.rs` is hash-locked by an archived change; put the Rust tests in a new test module (`workspaces_sessions.rs:1456-1485` shows the pattern).

Picker and launch:

- The picker opens only from `handleCreateSession` with at least one installed agent (`src/components/layout/useSidebarController.ts:286-325`). Zero agents spawns directly (`:301-306`). Its only caller is the sidebar name input (`src/components/layout/Sidebar.tsx:888`).
- `spawnSession` calls `create_session`, spawns environment shells, then `addAndPlaceSession` (`useSidebarController.ts:249-281`). The picker's `onPick` calls it (`Sidebar.tsx:410-415`).
- Other creators skip the modal: deep link (`src/lib/deepLinkRouter.ts:278,418`), issue worktree (`src/stores/linear.ts:831-852`), agent worktree requests (`src/stores/worktreeGate.ts:99-115`).
- The session is added as fresh (`src/stores/sessionActivation.ts:22`), so it launches without resume (`src/lib/launchMode.ts:6`).
- Claude Code gets the context as an appended system prompt file, no turn (`src-tauri/src/agents/claude_code/adapter.rs:292-299`).
- Codex folds it into the launch prompt on a fresh launch (`src-tauri/src/agents/codex/adapter.rs:407-417`). The PTY layer passes that as the positional prompt after `--` (`src-tauri/src/pty.rs:1003-1006`, `:2029`). `codex --help` shows `codex [OPTIONS] [PROMPT]`, the interactive start prompt. So it starts a turn.
- `linear_bind_issue` writes only the local row (`src-tauri/src/linear/mod.rs:482-491`). `linear_reinject_issue` with `submit` pastes and submits (`:582-598`).
- `pin_vault_note` refuses paths outside the vault and returns the stored list (`src-tauri/src/commands/obsidian.rs:401-422`). A duplicate pin is a no-op (`src-tauri/src/db/panels_misc.rs:21-28`).
- `VaultNoteChipInput` takes `value`, `onChange`, `workspaceId`, `vaultSubdir`; it returns absolute paths and searches titles (`src/components/settings/VaultNoteChipInput.tsx:18-60`). It keeps old results during the debounce and does not invalidate a request when the text is cleared (`:38-59`). It does not stop propagation, ignores keys while the list is closed (`:121-137`), and a removed chip takes the focus with it (`:80-95`).
- The modal container handles arrows, `Space`, `Enter` and digits for every bubbled key (`src/components/session/AgentPickerModal.tsx:261-301`). Its focus effect focuses the list for unknown rows (`:186-194`). `addRowIdx` is the current maximum (`:104-108`, `:273`).
- Vault availability is `get_obsidian_config({ workspaceId }).vault_root` (`src/stores/obsidian.ts:105-108`). `obsidianConfigAtom` follows the active workspace, not the picker's (`:99-103`).
- Linear availability is `linearConfiguredAtom`; issues are `linearIssuesAtom`, most recently updated first (`src/stores/linear.ts:218-223`, `src-tauri/src/linear/mirror.rs:619`).
- A toast takes `id`, `message`, `description`, `type` (`src/stores/toast.ts:6-18`).

## Execution order

1. `src-tauri/src/db/sessions.rs`: add `pinned_note_paths` to the INSERT, NULL when empty, deduplicated in order. 
   - `pinned_notes_watcher.rs`: `rebuild` compares a path-to-sessions map built by one pure function, not the path list.
   - Same file: one "session stored" function that runs an installed refresh hook when the session has pins. `lib.rs` installs the hook at setup, using `rebuild_pinned_watcher`. Both cores call it after the insert. Unset hook does nothing.
   - Risk: the rebuild locks the database; call it after the core dropped its guard, or it deadlocks.
   - Risk: the hook is process-wide; one Rust test installs it and filters by its own session ids.
   - `src/stores/obsidian.ts`: offer only when the session is in `liveSessionIdsAtom`, and add the session name to the text.
2. `src/stores/sessionContext.ts` (new): the picks type (note paths; issue id and identifier, or null) and one attach function. Pins run in pick order, then the bind. Each call has its own catch. The patched list is the last successful pin result, else the list `create_session` returned. At most one toast (fixed id). Note name is the file name without `.md`.
3. `useSidebarController.ts`: `spawnSession` takes the picks as a last parameter, default empty, and awaits the attach between `create_session` and placement. Risk: the default hides a missing forward; the walk covers it.
4. `VaultNoteChipInput.tsx`: optional input ref and accessible label. Results carry the text that asked for them; only current results show or accept `Enter`; every text change, also clearing, invalidates the request in flight. Consumed keys stop propagating. `Ctrl+Enter` passes through. `Enter` with text never bubbles. `Enter`/`Space` on a remove button do not bubble. After a removal the input takes the focus. Risk: the settings panel shares it; walk it.
5. `src/components/linear/LinearIssueChipInput.tsx` (new): same key, focus and list contract, single pick, exact identifier first, then mirror order, at most 8, none for empty text.
6. `src/components/session/SessionContextRows.tsx` (new) and `AgentPickerModal.tsx`: section, availability (config read on open), reset on open, compact positions after `addRowIdx` for the rows rendered, the current context row kept by identity, `ArrowDown` limit on the last rendered row, `onPick` gets the picks as a last argument, `Sidebar.tsx` forwards them. Every commit route (Enter, `1–9`, double-click, inputs) carries them. Each row wrapper makes its row current on focus.
   - Risk: the focus effect can steal focus from a remove button. Focus the search only when its row does not already hold the focus.
   - Risk: a late config read adds the notes row before the issue row and shifts its position. The identity keeps the highlight.
