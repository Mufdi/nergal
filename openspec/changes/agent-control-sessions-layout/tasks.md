## 0. Re-verify FRI-687 facts

- [ ] 0.1 Read `implementation.md` and re-check every fact marked "(FRI-687, re-verify after merge)" against the merged `ctl/` code; update line numbers in `implementation.md` and note any renamed symbol (`execute`, `Precheck`, `CtlHost`, `classify_caller`, `TAURI_COMMANDS`, `SHORTCUT_ACTIONS`).

## 1. Core extractions (no behavior change)

- [ ] 1.1 Test (Red): pin the current behavior of `create_workspace`, `create_session`, `terminal_search`, `list_worktree_requests`, `deny_worktree_request` with tests that call the new `*_core` functions and fail to compile until they exist (`create_workspace_core(&Database, &Path)`, `create_session_core`, `terminal_search_core`, `list_worktree_requests_core`, `deny_worktree_core`, `resume_session_core`).
- [ ] 1.2 Extract `create_workspace_core` from `src-tauri/src/commands/workspaces_sessions.rs:130`; the Tauri command calls it.
- [ ] 1.3 Extract `create_session_core` from `workspaces_sessions.rs:465`.
- [ ] 1.4 Extract `list_worktree_requests_core`, `deny_worktree_core` and `resume_session_core` from `src-tauri/src/mcp/worktree_sessions.rs:780`, `:798`, `:923`.
- [ ] 1.5 Extract `terminal_search_core` from `src-tauri/src/pty.rs:3575`.
- [ ] 1.6 Confirm the existing tests of the wrapped commands still pass unchanged.

## 2. Pipeline: precheck, transport, host

- [ ] 2.1 Test (Red): scenarios "Create obeys the spawn limits", "Bypassed target asks", "Ordinary target does not ask", "Flat spelling of an escalation input", "Never rule does not ask", "Free mode skips the dialogs of the new commands", "Self approval", "Rate limit counts resume" as `execute_tests.rs` cases over `FakeHost` (forced-destructive precheck, table over free mode on/off).
- [ ] 2.2 Add `PrecheckOutcome { force_destructive }` and the variants `Precheck::CreateSession`, `SendTarget`, `ApproveRequest` in `src-tauri/src/ctl/registry.rs`; thread the outcome through `run_call` (`ctl/mod.rs:204`).
- [ ] 2.3 Add a `Transport` (cli or mcp) parameter to `execute` (`ctl/mod.rs:139`) and write it to the activity record instead of the hard-coded `"cli"` (`:180`).
- [ ] 2.4 Add the new `CtlHost` methods (`implementation.md` section B) to `ctl/host.rs`, `AppCtlHost` (`ctl/app_host.rs`) and the scripted `FakeHost` (`ctl/fake_host.rs`).
- [ ] 2.5 Add `SessionDelivery::not_ready_reason` in `src-tauri/src/mcp/delivery.rs` next to `ready_for_wake` (`:51`) and `draft_clean` (`:74`) with a unit test per reason.

## 3. Workspace commands

- [ ] 3.1 Test (Red): scenarios "Create a workspace", "Create is idempotent", "Create rejects a file", "Delete asks first and honors the Undo window", "Delete needs the window", "Reorder rejects a partial list", "Reorder persists", "Directory override asks, clearing does not", "Env shell command asks", "Init git" in `ctl/commands/workspace_tests.rs`.
- [ ] 3.2 Implement `workspace.get`, `workspace.create`, `workspace.delete`, `workspace.reorder`, `workspace.set-openspec-dir`, `workspace.set-plans-dir`, `workspace.set-env-shells`, `workspace.init-git` in `ctl/commands/workspace.rs` with the rules of the design table; register in `ctl/commands/mod.rs`.
- [ ] 3.3 Add the internal specs `ui.workspace-upsert`, `ui.workspaces-reordered`, `ui.workspace-delete`, `ui.openspec-retarget` (`public: false`, frontend executor).

## 4. Session commands

- [ ] 4.1 Test (Red): scenarios "Create a session with a first prompt", "First session of a workspace", "Escalation input or env shell asks", "Plain create does not ask", "Rename", "Delete refuses the last root session", "Delete is soft and asks", "Search the output", "Search caps the result" in `ctl/commands/session_tests.rs`.
- [ ] 4.2 Implement `session.create`, `session.rename`, `session.delete`, `session.set-env-shells`, `session.search-output`; add internal specs `ui.session-renamed` and `ui.session-delete`.
- [ ] 4.3 Test (Red): scenarios "Delivered to an idle agent", "Busy agent gets nothing", "Session without a terminal", "Self send is refused", "Paste markers are stripped" against a scripted `SessionDelivery`.
- [ ] 4.4 Implement `session.send` with `try_mark_in_flight`, `ready_for_wake`, `draft_clean`, `sanitize_for_pty`, `wake_idle`, and the settle oneshot; release the in-flight marker on every exit path.
- [ ] 4.5 Test (Red): scenarios "Revive with a message", "Live session" (resume); then implement `session.resume`.

## 5. Worktree gate commands

- [ ] 5.1 Test (Red): scenarios "Approval through ctl reuses the core", "Feature switch still halts approval", "Agent control off keeps the gate human", "A requester cannot approve itself", "Deny through ctl", "Approve a waiting request", "Deny", "Request already resolved", "Listing" in `ctl/commands/worktree_tests.rs`.
- [ ] 5.2 Implement `worktree.list`, `worktree.approve` (always destructive, `require_feature_flag: true`), `worktree.deny` in `ctl/commands/worktree.rs`.

## 6. Frontend foundations

- [ ] 6.1 Test (Red): vitest for `openPanel` ("Panel open does not toggle", "Panel open expands a collapsed panel"), for `sidebarCollapsedAtom` mirroring ("Sidebar opens"), and for `settingsSectionRequestAtom` being consumed and cleared ("Settings opens on a section").
- [ ] 6.2 Add `sidebarCollapsedAtom` to `src/stores/layout.ts` and write it from the effect at `src/components/layout/Workspace.tsx:116`.
- [ ] 6.3 Extract `openPanel` from `togglePanel` (`src/stores/shortcuts.ts:165`); keep the existing `togglePanel` tests green.
- [ ] 6.4 Add `settingsSectionRequestAtom` to `src/stores/config.ts` and consume it in `SettingsPanel.tsx`.

## 7. Layout commands

- [ ] 7.1 Test (Red): scenarios "Layout snapshot", "Idempotent layout set", "Sidebar opens", "Split needs room", "Close refuses a shell pane", "Close a shell pane asks", "Focus a pane by direction", "Unknown view", "Dirty tab is protected", "Discarding a dirty tab asks", "Open and reopen a tab", "Quake shell lifecycle", "Closing a quake shell asks", "Zen without a target", "Unknown Settings section", "Palette", "Window not ready": Rust spec tests in `ctl/commands/layout_tests.rs` (args, destructive rule) and vitest handler tests in `src/lib/ctl/handlers.test.ts`.
- [ ] 7.2 Implement the Rust specs in `ctl/commands/layout.rs` (`layout.get`, `layout.set`, `pane.*`, `panel.*`, `tab.*`, `quake.*`, `zen.set`, `settings.open`, `settings.close`, `palette.set`).
- [ ] 7.3 Implement the frontend handlers in `src/lib/ctl/handlers.ts` and update `src/lib/ctl/frontend-commands.json` (public and internal names); the equality test and the "every name has a handler" test must pass.

## 8. `ui.action` and the classification table

- [ ] 8.1 Test (Red): scenarios "Classification table is complete", "New shortcut without a row", "Removed shortcut leaves a row", "Palette-only action is classified too", "Open the Git view by id", "Ship asks with free mode off", "Ship in free mode", "Target a session", "Zone makes a tab action deterministic", "Closing a session tab asks unless the zone is the panel", "Excluded action", "Palette action points to its command", "Unknown id", "Listing".
- [ ] 8.2 Write `ctl/commands/ui_actions.rs` with the 79 rows of design D9 and the test that parses the ids out of `src/stores/shortcuts.ts`; the failure message ends with `Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs`.
- [ ] 8.3 Implement `ui.actions` (backend) and `ui.action` (frontend handler: activate session, set zone, run handler).

## 9. Activity log cuts

- [ ] 9.1 Test (Red): scenarios "Long prompt is cut", "Env shell command is cut" in `ctl/redact_tests.rs`.
- [ ] 9.2 Extend `ctl/redact.rs`: `text`, `message`, `prompt` to 80 characters; env shell commands to label plus 40 characters; `ordered_ids` to a count.

## 10. Ledger

- [ ] 10.1 Test (Red): scenarios "No pending entry for this sub-issue", "Session and workspace commands are covered", "Shortcut actions are covered", "Re-tag keeps a reason" in `ctl/coverage_tests.rs`.
- [ ] 10.2 Update `ctl/coverage.rs` as listed in design D13; re-tag the nine `cross_session_*` entries to `Pending("FRI-690")`.

## 11. MCP tools

- [ ] 11.1 Test (Red): scenarios "Tool list holds the two tools", "ctl runs theme.set like the CLI", "Refusal is an error result", "Help works while off", "Destructive call over MCP asks", "MCP server off blocks the tool but not the CLI", "Closed connection cancels a waiting ctl tool call", "Unknown command", "Initialize instructions mention ctl_help", plus the annotation scenarios ("tools/list carries the annotations", "the degraded shim returns the same annotations", "no tool is left unclassified", "no tool needs Codex approval in auto mode", "Codex in the auto preset calls ctl", "Codex runs state-changing tools without an approval prompt") in `mcp/` tests.
- [ ] 11.2 Add `ctl_route` and `tool_result` in `src-tauri/src/mcp/mod.rs`; replace the two `nergal/ctl` checks (`:509`, `:983`); gate the tool on `mcp_server_enabled`.
- [ ] 11.3 Add the `ctl` and `ctl_help` entries to `tool_definitions()` (`:316`), update the shim list and the `instructions` text (`:275`).

## 12. Skill

- [ ] 12.1 Test (Red): scenarios "Install on enable", "Codex gets the skill too", "One directory fails", "Install on enable through ctl", "Remove on disable", "A file the user wrote is kept", "Startup reconcile", "Startup removes a stale skill", "Unwritable directory", "Skill text is current" in `src-tauri/src/agent_skill_tests.rs` with a temp `SkillTarget`.
- [ ] 12.2 Write `src-tauri/src/agent_skill.rs` and `src-tauri/resources/agent-skill/nergal/SKILL.md` (frontmatter with name and description, then the marker line; prefers the MCP tools, says the shell CLI cannot reach Nergal inside Codex's sandbox, notes Claude Code's optional sandbox; points to `nergal ctl help --json`; no command list).
- [ ] 12.3 Call `sync` for both targets (Claude Code and Codex user skills directories) from `agent_control_set`, the `agent-control.set` executor and `lib.rs` setup.

## 13. Docs

- [ ] 13.1 Add the agent-control classification note to `docs/shortcuts.md` and the new modules to `docs/architecture.md` (no keybinding change).

## 14. Verification

- [ ] 14.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`.
- [ ] 14.2 `npx tsc --noEmit` and `pnpm test`.
- [ ] 14.3 `env -C <worktree> openspec validate agent-control-sessions-layout` passes.
- [ ] 14.4 Comment audit: `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY.
- [ ] 14.5 Path and voseo sweep over new files: no real machine paths (home directory or scratchpad), no voseo.
- [ ] 14.6 Manual walk (real UI), reduced to what needs a human eye:
  - Run `nergal ctl session.create` with `workspace` and `prompt` from an external terminal with free mode off. The dialog appears only if an escalation input is set; the session opens in the sidebar.
  - Run `nergal ctl session.delete` on a worktree session. The dialog appears; after Allow, the sidebar shows the Undo toast, and Undo restores the row.
  - Run `nergal ctl session.send` to a busy session, then to an idle one. The first answers `not_ready`; the second pastes and submits.
  - Run `nergal ctl layout.set` with `sidebar=collapsed`, then `panel.open` for `git` twice. The sidebar collapses; the Git view stays open on the second call.
  - Run `nergal ctl ui.action id=ship-session` with free mode off. The dialog names the action; Deny leaves the Ship dialog closed.
  - Turn agent control on in Settings. The skill file appears in both Claude Code's and Codex's user skills directories; turn it off and both files disappear.
  - From an MCP-enabled agent, call the `ctl` tool with `command=help`. It returns the command list without a dialog.
  - Claude Code: ask it to change the theme. It finds the `nergal` skill, uses `ctl` (or `nergal ctl`) and the theme changes.
  - Codex in the auto preset: ask it to change the theme. It uses the MCP `ctl` tool with no approval error, and the theme changes.
