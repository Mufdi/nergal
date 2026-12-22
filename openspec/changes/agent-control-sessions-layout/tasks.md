## 0. Re-verify FRI-687 facts

- [x] 0.1 Read `implementation.md` and re-check every fact marked "(FRI-687, re-verify after merge)" against the merged `ctl/` code; update line numbers in `implementation.md` and note any renamed symbol (`execute`, `Precheck`, `ConfirmPrompt`, `CtlHost`, `classify_caller`, `TAURI_COMMANDS`, `SHORTCUT_ACTIONS`). Do not re-plan what FRI-687 already ships (auto cap, resume escalation from stored options, dialog ordering, Allow delay, Deny cooldown, `peer` column).
- [x] 0.2 Verify the Claude Code default MCP tool timeout (documentation or the shipped binary, never the user's config files). If it is at or above the 120 s budget, Nergal sets no `MCP_TOOL_TIMEOUT`; if below, the launch environment raises it to the budget only when the user's own value is lower or unset, and never lowers anything. Record the result in `implementation.md`.

## 1. Core extractions

- [x] 1.1 Test (Red): tests of the core functions (`create_workspace_core(&Database, &Path)`, `terminal_search_core`, `list_worktree_requests_core`, `deny_worktree_core`, `resume_session_core`) that fail to compile until the cores exist and assert their output and the resulting database state. The Tauri bodies cannot be called in a test (`tauri` has no `test` feature, so no `State` can be built), so these tests do not characterize the old code; the extraction is mechanical and the gate tests that exist today stay green.
- [x] 1.2 Extract `create_workspace_core` from `src-tauri/src/commands/workspaces_sessions.rs:130`; the Tauri command calls it.
- [x] 1.3 Extract `create_session_core` from `workspaces_sessions.rs:465`.
- [x] 1.4 Extract `list_worktree_requests_core`, `deny_worktree_core` and `resume_session_core` from `src-tauri/src/mcp/worktree_sessions.rs:818`, `:836`, `:961` (re-verify).
- [x] 1.5 Extract `terminal_search_core` from `src-tauri/src/pty.rs:3575`.
- [x] 1.6 Confirm the new core tests and the existing worktree gate tests pass against the wrappers.
- [x] 1.7 Test (Red): scenarios "Two creates in the same second" and "Insert failure leaves no worktree", plus agent resolution (`agent_overrides`, then `default_agent`, then Claude Code; unknown agent is `invalid_args`) on `create_session_core`.
- [x] 1.8 Give `create_session_core` the resolved agent and a `BuildStamp`, derive the slug with `derive_worktree_slug_unique` (`commands/workspaces_sessions.rs:51`), and remove the built worktree when the insert fails. This changes the id and slug text for every session the core creates, the sidebar path included, deliberately. Route the root-session case through `check_create` too (`SpawnKind::Create` applies the cap and the disk check).

## 2. Pipeline: precheck, transport, host

- [x] 2.1 Test (Red): scenarios "Create obeys the spawn limits", "Bypassed target asks", "Ordinary target does not ask", "Flat spelling of an escalation input", "Never rule does not ask", "Free mode skips the dialogs of the new commands", "Self approval", "Rate limit counts resume", "Codex preset target asks", "Resume of an escalating session asks", "Approve shows the escalation", "Delete shows names, not ids", "Forced destructive call shows the precheck reason" as `execute_tests.rs` cases over `FakeHost` (forced-destructive precheck, table over free mode on/off).
- [x] 2.2 Add `PrecheckOutcome { force_destructive, details }` and the variants `Precheck::CreateSession`, `SendTarget`, `ResumeTarget`, `OpenTarget`, `ApproveRequest`, `DeleteSession`, `DeleteWorkspace`; add `session_escalates(agent, options, live_mode)` on top of the existing `launch_escalates` (`mcp/worktree_sessions.rs:307`, name and signature unchanged) without touching `try_auto_approve`; move the inline `session.open` forced-destructive path of `run_call` (`ctl/mod.rs:229-242`) into `OpenTarget` and delete it there; thread the outcome through `run_call` (`ctl/mod.rs:210`). Test (Red) first: "Open a dormant auto session", "Resume of an escalating session asks", "Codex preset target asks".
- [x] 2.3 Add a `Transport` (cli or mcp) parameter to `execute` (`ctl/mod.rs:139`) and write it to the activity record instead of the hard-coded `"cli"` (`:180`).
- [x] 2.4 Add the new `CtlHost` methods (`implementation.md` section B) to `ctl/host.rs`, `AppCtlHost` (`ctl/app_host.rs`) and the scripted `FakeHost` (`ctl/fake_host.rs`).
- [x] 2.5 Add `SessionDelivery::not_ready_reason` in `src-tauri/src/mcp/delivery.rs` next to `ready_for_wake` (`:196`) and `draft_clean` (`:74`) with a unit test per reason, `in_flight` included.
- [x] 2.6 Test (Red): "Approve shows the escalation", "Delete shows names, not ids", "A forged name cannot fake a line" at both ends: a Rust test that `ConfirmPrompt` and the `ctl:confirm` payload carry escaped, cut `details`, and a vitest that `confirmBody` renders them before the arguments. Then add the `details` field to `ConfirmPrompt` (`ctl/host.rs:27`), the payload (`ctl/bridge.rs:159`) and `confirmBody` (`src/lib/ctl/bridge.ts:23`), escaping every value with `visible` (`ctl/redact.rs:106`).
- [x] 2.7 Test (Red): `permission_mode` of a Claude Code hook payload (`UserPromptSubmit`, `Stop`, `PreToolUse`; the `HOOKS` rows of `setup.rs` at `:93`, `:101`, `:83`, `:33`, `:51`, `:122`) is stored per session and read by `session_escalates` ("Codex preset target asks" and a live `bypassPermissions` case), and `nergal hook` (`hooks/cli.rs:56`) forwards the field to the socket; then read it from the raw JSON in `hooks/server.rs` before the `HookEvent` enum drops it, store it in `AgentRuntimeState` and add the getter. Codex events leave it `None`. The stale value after a Shift+Tab switch is an accepted risk.
- [x] 2.8 Test (Red): "Two sends in a row", "The hold ends with the turn", "The hold expires", "Drain waits for the hold" with a fake `SessionDelivery` that records `hold_wake` (the shared helper `wake_with_hold` used by `session.send`, `drain_idle`, `deliver_rename` and `notify_outcome`), plus state tests for owner change and `release_notes` clearing the hold and for a `begin_turn` that arrives right after the paste; then build `hold_wake`, `wake_held` and the `ready_for_wake` check (`implementation.md` B3). The drain behavior change is intended; keep the existing drain tests green.
- [x] 2.9 Test (Red): "Plain create counts towards the auto cap", "Session in a non-git workspace" and a test that a ticket of kind resume skips the cap and disk check; then give `session.create`, `session.resume`, `worktree.approve` and `session.create-worktree` (`ctl/commands/session.rs:275`) the one ticket rule (`try_acquire` after a dialog, `try_acquire_auto` with `register_session` otherwise), using the resume kind for sessions without a worktree.

## 3. Workspace commands

- [x] 3.1 Test (Red): scenarios "Create a workspace", "Create is idempotent", "Stored path was not canonical", "Create rejects a file", "Relative workspace path", "Equivalent paths are one workspace", "Delete asks first and honors the Undo window", "Delete needs the window", "Double delete", "Reorder rejects a partial list", "Reorder persists", "Directory override asks, clearing does not", "Env shell command asks", "Init git" in `ctl/commands/workspace_tests.rs`.
- [x] 3.2 Implement `workspace.get`, `workspace.create`, `workspace.delete`, `workspace.reorder`, `workspace.set-openspec-dir`, `workspace.set-plans-dir`, `workspace.set-env-shells`, `workspace.init-git` in `ctl/commands/workspace.rs` with the rules of the design table; register in `ctl/commands/mod.rs`.
- [x] 3.3 Add the internal specs `ui.workspace-upsert`, `ui.workspaces-reordered`, `ui.workspace-delete`, `ui.openspec-retarget` (`public: false`, frontend executor).

## 4. Session commands

- [x] 4.1 Test (Red): scenarios "Create a session with a first prompt", "First session of a workspace", "Escalation input or env shell asks", "Plain create does not ask", "Rename", "Delete refuses the last root session", "Delete is soft and asks", "Search the output", "Search caps the result", "Search over the length limit", "Search groups by row" in `ctl/commands/session_tests.rs`.
- [x] 4.2 Implement `session.create`, `session.rename`, `session.delete`, `session.set-env-shells`, `session.search-output`; add internal specs `ui.session-renamed` and `ui.session-delete`.
- [x] 4.3 Test (Red): scenarios "Delivered to an idle agent", "Busy agent gets nothing", "Session without a terminal", "Self send is refused", "Paste markers are stripped", "Send to a session being deleted", "Session not listed by the window" against a scripted `SessionDelivery` (the hold scenarios live in task 2.8).
- [x] 4.4 Implement `session.send` with `try_mark_in_flight`, `ready_for_wake` (which now includes the wake hold), `draft_clean`, `sanitize_for_pty`, `wake_idle`, and the settle oneshot; release the in-flight marker on every exit path.
- [x] 4.5 Test (Red): scenarios "Revive with a message", "Live session", "Message needs a session requester" (resume); then implement `session.resume` with the escalation precheck, the global spawn budget and the grace-window check.

## 5. Worktree gate commands

- [x] 5.1 Test (Red): scenarios "Approval through ctl reuses the core", "Feature switch still halts approval", "Agent control off keeps the gate human", "A requester cannot approve itself", "Deny through ctl", "Approve a waiting request", "Deny", "Request already resolved", "Listing", "Approve obeys the spawn guard", "Deny names the caller" in `ctl/commands/worktree_tests.rs`.
- [x] 5.2 Implement `worktree.list`, `worktree.approve` (always destructive, `require_feature_flag: true`), `worktree.deny` in `ctl/commands/worktree.rs`.

## 6. Frontend foundations

- [x] 6.1 Test (Red): vitest for `applyPanelRequest` with fake panel references (`isCollapsed`, `collapse`, `expand`): a request to the current state calls nothing, a request to the other state calls the one method, no focus function is called ("Two layout calls in a row", "Panel request uses the real control", "Sidebar opens"); for the focus-free `openPanel` and `ui.action` restoring the zone ("Focus zone is restored"); for `discardTabAction` ("Discard is reported"); for `openPanel` ("Panel open does not toggle", "Panel open expands a collapsed panel"); and for `settingsSectionRequestAtom` being consumed and cleared ("Settings opens on a section").
- [x] 6.2 Add `src/components/layout/panelRequests.ts` (`applyPanelRequest`) and the `sidebarCollapsedAtom` and `rightCollapsedAtom` mirrors in `src/stores/layout.ts`; in `Workspace.tsx` register the two panel references for the `layout.set` handler, clear `sidebarAutoCollapsedRef` (`:79`) on a sidebar request, and write the mirrors from the existing `onResize` callbacks (`:373-375`, `:422`). Do not write the flags directly and do not call `handleToggleRight`. `fullscreen` writes `terminalFullscreenAtom`.
- [x] 6.3 Extract `openPanel` from `togglePanel` (`src/stores/shortcuts.ts:165`) with an option that skips the `focusZone("panel")` call for agent-initiated opens; keep the existing `togglePanel` tests green.
- [x] 6.4 Add `settingsSectionRequestAtom` to `src/stores/config.ts` and consume it in `SettingsPanel.tsx`.

## 7. Layout commands

- [x] 7.1 Test (Red): scenarios "Layout snapshot", "Idempotent layout set", "Sidebar opens", "Split needs room", "Close refuses a shell pane", "Close a shell pane asks", "Focus a pane by direction", "Unknown view", "Dirty tab is protected", "Discarding a dirty tab asks", "Open and reopen a tab", "Quake shell lifecycle", "Closing a quake shell asks", "Zen without a target", "Action with no effect", "Unknown Settings section", "Palette", "Window not ready", "Two layout calls in a row", "Focus zone is restored", "Other session is refused", "Panel request uses the real control", "Discard is reported": Rust spec tests in `ctl/commands/layout_tests.rs` (args, destructive rule) and vitest handler tests in `src/lib/ctl/handlers.test.ts` that cover every internal handler (`ui.workspace-upsert`, `ui.workspaces-reordered`, `ui.session-renamed`, `ui.workspace-delete`, `ui.session-delete`, `ui.openspec-retarget`, `ui.pending-deletes`) and the frontend halves of "Delete asks first and honors the Undo window", "Delete is soft and asks" and "Double delete".
- [x] 7.2 Implement the Rust specs in `ctl/commands/layout.rs` (`layout.get`, `layout.set`, `pane.*`, `panel.*`, `tab.*`, `quake.*`, `zen.set`, `settings.open`, `settings.close`, `palette.set`).
- [x] 7.3 Implement the frontend handlers in `src/lib/ctl/handlers.ts` and update `src/lib/ctl/frontend-commands.json` (public and internal names); the equality test and the "every name has a handler" test must pass.

## 8. `ui.action` and the classification table

- [x] 8.1 Test (Red): scenarios "Classification table is complete", "New shortcut without a row", "Removed shortcut leaves a row", "Palette-only action is classified too", "Open the Git view by id", "Ship asks with free mode off", "Ship in free mode", "Other session is refused", "Zone makes a tab action deterministic", "Closing a session tab asks unless the zone is the panel", "Excluded action", "Frozen action", "Palette action points to its command", "Unknown id", "Listing".
- [x] 8.2 Write `ctl/commands/ui_actions.rs` with the 79 rows of design D9 and the test that parses the ids out of `src/stores/shortcuts.ts`; the failure message ends with `Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs`.
- [x] 8.3 Implement `ui.actions` (backend) and `ui.action` (frontend handler: `session_id` must equal the active session or the call returns `not_active`; set the zone, run the handler, restore the zone). Mark `session-1` to `session-9` excluded in the table (use `session.open`).

## 9. Activity log cuts

- [x] 9.1 Test (Red): scenarios "Long prompt is cut", "Env shell command is cut" in `ctl/redact_tests.rs`.
- [x] 9.2 Extend `ctl/redact.rs`: `text`, `message`, `prompt` to 80 characters; env shell commands to label plus 40 characters; `ordered_ids` to a count.

## 10. Ledger

- [x] 10.1 Test (Red): scenarios "No pending entry for this sub-issue", "Session and workspace commands are covered", "Shortcut actions are covered", "Re-tag keeps a reason" in `ctl/coverage_tests.rs`.
- [x] 10.2 Update `ctl/coverage.rs` as listed in design D13 and agreed with the committed FRI-689 and FRI-690 plans: cover `init_git_repo`, `set_workspace_openspec_dir`, `set_workspace_plans_dir`; leave the two getters and `search` to FRI-689; re-tag the nine `cross_session_*` entries to `Pending("FRI-690")`; reclassify `create_session` and `terminal_search`.

## 11. MCP tools

- [x] 11.1 Test (Red): scenarios "Tool list holds the two tools", "ctl runs theme.set like the CLI", "Refusal is an error result", "Help works while off", "Destructive call over MCP asks", "MCP server off blocks the tool but not the CLI", "Unknown command", "Initialize instructions mention ctl_help", plus the annotation scenarios ("tools/list carries the annotations", "the degraded shim returns the same annotations", "no tool is left unclassified", "no tool needs Codex approval in auto mode") in `mcp/` tests. The timeout, budget and shim scenarios are in 11.5 and 11.6.
- [x] 11.2 Add `ctl_route` and `tool_result` in `src-tauri/src/mcp/mod.rs`; replace the two `nergal/ctl` checks (`:509`, `:983`); gate the tool on `mcp_server_enabled`.
- [x] 11.3 Add the `ctl` and `ctl_help` entries to `tool_definitions()` (`:316`), update the shim list and the `instructions` text (`:275`).
- [x] 11.4 Test (Red): "Codex registration carries the timeout", "Existing Codex entry is reconciled", "A higher user value is kept" on `apply_codex_registration`, plus a case with another user key in the entry and a changed command. Then rewrite the function (`mcp/registration.rs:124`) to edit an existing entry in place instead of returning early or rebuilding the table, and confirm the startup sync (`lib.rs:1031`) reaches it.
- [x] 11.5 Test (Red): "Claude launch never lowers a timeout", "The dialog closes before the client gives up" and "A slow command returns still_running" (a `CallBudget` injected into `execute`, smaller than the dialog, and a fake command that outlasts it), plus `confirmation_expired` before a start with too little budget left. Implement `CallBudget` (120 s), the execution allowance function in `ctl/registry.rs` (60 s for the four creating commands), the shortened confirmation wait for transport `mcp`, the spawned executor task that finishes after `still_running` and writes the activity record, and the launch-environment rule of task 0.2.
- [x] 11.6 Test (Red): "A dialog does not block other tools", "Cancel closes the dialog", "Requests do not queue" and "A closed connection cancels the dialog" against `run_with(reader, writer, connect)` with fake connections (and, for the last, the daemon close watch). Rewrite `mcp/shim.rs` as the concurrent per-request design (`implementation.md` G): session hint in every request, the daemon latching the hint from any request (`mcp/mod.rs:971-980`), cancel by request id, per-request degraded answers. Document in the doc comment why each connection carries exactly one request (WHY: the daemon close watch reads one byte of the connection).
- [x] 11.7 Add the internal frontend command `ui.pending-deletes` and the backend check that returns `pending_delete` for the targets of "Sessions inside a delete grace window are not targets".

## 12. Skill

- [x] 12.1 Test (Red): scenarios "Install on enable", "One directory fails", "Config dir override", "Install on enable through ctl", "Remove on disable", "A file the user wrote is kept", "Startup reconcile", "Startup removes a stale skill", "Unwritable directory", "Skill text is current" in `src-tauri/src/agent_skill_tests.rs` with a temp `SkillTarget`.
- [x] 12.2 Write `src-tauri/src/agent_skill.rs` and `src-tauri/resources/agent-skill/nergal/SKILL.md` (frontmatter with name and description, then the marker line; prefers the MCP tools, says the shell CLI cannot reach Nergal inside Codex's sandbox, notes Claude Code's optional sandbox; points to `nergal ctl help --json`; no command list).
- [x] 12.3 Call `sync` for both targets (Claude Code and Codex user skills directories) from `agent_control_set`, the `agent-control.set` executor and `lib.rs` setup.

## 13. Docs

- [x] 13.1 Add the agent-control classification note to `docs/shortcuts.md` and the new modules to `docs/architecture.md` (no keybinding change).

## 14. Walk fix: the settings `defaultMode` of a Claude Code session (design Revision 3)

- [x] 14.1 Test (Red): "Settings default mode escalates before the first hook", "Unparsable settings layer asks", "Reported mode wins over the settings" as unit tests of the layer reader (`agents/claude_code/default_mode_tests.rs`) and of `session_escalates_at` (`mcp/worktree_sessions_settings_mode_tests.rs`).
- [x] 14.2 Implement `ConfiguredMode`, `settings_layers`, `first_default_mode` and the per-OS managed settings path in `agents/claude_code/default_mode.rs`.
- [x] 14.3 Implement `session_escalates_at` and route `target_unprompted` (`ctl/commands/common.rs`), the `session.create` and `session.create-worktree` prechecks (`ctl/precheck.rs`) and `request_escalates` (`mcp/worktree_sessions.rs`) through it, with the session's worktree, else the workspace repository, as the cwd.

## 15. Verify fix: the settings a new worktree sees (design Revision 4)

- [x] 15.1 Test (Red): "New worktree session ignores the local layer that git does not copy", "Local layer of the repository still counts for a new worktree", "Claude config directory holds the user layer", "Resume request reads the target worktree" as unit tests of the layer reader (`agents/claude_code/default_mode_tests.rs`) and of the escalation helpers (`mcp/worktree_sessions_settings_mode_tests.rs`).
- [x] 15.2 Resolve the user layer from `CLAUDE_CONFIG_DIR` (non-empty), else `~/.claude`, in `agents/claude_code/default_mode.rs`, and add the reader without the local layer.
- [x] 15.3 Judge both views in the `session.create-worktree` precheck, the `session.create` precheck of a worktree session and `request_escalates` for a create request; read a resume request at the target worktree stored by `refresh_resume_escalation`.

## 16. Walk fix: mouse reports do not dirty the draft (design Revision 5)

- [x] 16.1 Test (Red): "Scroll and mouse writes dirty the draft", "Wheel and click with mouse reporting on keep the draft empty", "A dirty draft stays dirty after a click", replacing `a_wheel_tick_dirties_the_draft_only_on_the_alt_screen` and `a_mouse_press_dirties_the_draft_only_while_mouse_reporting_is_on` in `src-tauri/src/pty_launch_rename_input_tests.rs`.
- [x] 16.2 `terminal_scroll_inner` notes an edit only on the alt screen with mouse reporting off; `terminal_mouse_button_inner` notes no edit.

## 17. Frontend review fixes

- [x] 17.1 Test (Red): "Escape closes an unarmed palette without reaching the agent" and "Arming the palette moves the focus to its input", plus "Palette opened by an agent ignores Enter" for arrows typed in the terminal.
- [x] 17.2 Command palette: while unarmed, Escape is taken in the capture phase (closes the palette, never reaches the terminal) and arrows and Enter are left to the focused element; arming from the shortcut or a click focuses the palette input.

## 18. Walk fix: a top bar button for the shell pane

- [x] 18.1 `TopBar.tsx`: "Shell pane" button next to the quake button (same `Tooltip` and button markup, `aria-label="Shell Pane"`, tooltip `Shell Pane (Alt+})`, icon distinct from the quake one), calling `openShellPane` from `src/stores/shortcuts.ts`; shown while a session is active.
- [x] 18.2 Check on the installed app: "The top bar shell button opens a shell pane", read back with `nergal ctl layout.get` (two panes, shell focused at index 1), plus a screenshot of the top bar.

## 19. Verification

- [x] 19.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`.
- [x] 19.2 `npx tsc --noEmit` and `pnpm test`.
- [x] 19.3 `env -C <worktree> openspec validate agent-control-sessions-layout` passes.
- [x] 19.4 Comment audit: `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY.
- [x] 19.5 Path and voseo sweep over new files: no real machine paths (home directory or scratchpad), no voseo.
- [x] 19.6 Manual walk (real UI), reduced to what needs a human eye:
  - Run `nergal ctl session.create` with `workspace` and `prompt` from an external terminal with free mode off. The dialog appears only if an escalation input is set; the session opens in the sidebar.
  - Run `nergal ctl session.delete` on a worktree session. The dialog appears; after Allow, the sidebar shows the Undo toast, and Undo restores the row.
  - Run `nergal ctl session.send` to a busy session, then to an idle one. The first answers `not_ready`; the second pastes and submits.
  - Run `nergal ctl layout.set` with `sidebar=collapsed`, then `panel.open` for `git` twice. The sidebar collapses; the Git view stays open on the second call.
  - Run `nergal ctl ui.action id=ship-session` with free mode off. The dialog names the action; Deny leaves the Ship dialog closed.
  - Turn agent control on in Settings. The skill file appears in both Claude Code's and Codex's user skills directories; turn it off and both files disappear.
  - From an MCP-enabled agent, call the `ctl` tool with `command=help`. It returns the command list without a dialog.
  - Codex in the auto preset: run a destructive `ctl` call (for example `session.delete`), wait about 70 seconds and click Allow. The call still returns its result (the registered tool timeout is above the dialog timeout).
  - Codex gets the skill: after enabling agent control, a new Codex session finds the `nergal` skill ("Codex gets the skill too", "Codex in the auto preset calls ctl" and "Codex runs state-changing tools without an approval prompt" are walk checks, not `cargo test`).
  - Claude Code: ask it to change the theme. It finds the `nergal` skill, uses `ctl` (or `nergal ctl`) and the theme changes.
  - Codex in the auto preset: ask it to change the theme. It uses the MCP `ctl` tool with no approval error, and the theme changes.
  - With `permissions.defaultMode` `auto` in the user's Claude settings and free mode off, run `nergal ctl session.create` with a prompt, then `session.send` to the new session within a second. Both ask.
  - With `permissions.defaultMode` `auto` in the user's Claude settings and `defaultMode` `default` in the repository's `.claude/settings.local.json`, run `nergal ctl session.create-worktree` with a prompt and free mode off. It asks.
  - In an idle Claude Code session with an empty input box, click inside the pane and scroll it, then run `nergal ctl session.send` to it. The text is pasted and submitted; no `draft_dirty`.
