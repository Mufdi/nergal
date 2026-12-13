Linear: FRI-688 (parent FRI-679)

## Why

`agent-control-foundation` (FRI-687) gives an agent the `nergal ctl` CLI, the switches and fourteen commands. An agent still cannot create a workspace, rename or delete a session, tell a live session what to do, approve a worktree request, or move the window layout. It cannot reach the MCP surface either: the CLI exists, but no MCP tool carries a `ctl` call, and no skill teaches an agent that the CLI exists. This change adds the sessions, workspaces and layout domain, exposes the whole registry as two MCP tools, and installs a skill for Claude Code. It is sub-issue 2 of FRI-679.

Ceremony: **deep**. The change adds about forty commands across the daemon, the frontend stores, the MCP registry and the filesystem (skill install). It extends the authorization pipeline of FRI-687 in three places.

## What Changes

- New commands in the registry of FRI-687, with a destructive rule each (full table in `design.md`):
  - Workspaces: `workspace.get`, `workspace.create`, `workspace.delete`, `workspace.reorder`, `workspace.set-openspec-dir`, `workspace.set-plans-dir`, `workspace.set-env-shells`, `workspace.init-git`.
  - Sessions: `session.create` (a normal session, with an optional first prompt), `session.rename`, `session.delete`, `session.send`, `session.resume`, `session.set-env-shells`, `session.search-output`.
  - Worktree gate: `worktree.list`, `worktree.approve`, `worktree.deny`.
  - Layout: `layout.get`, `layout.set`, `pane.split`, `pane.close`, `pane.close-shell`, `pane.focus`, `pane.open-shell`, `panel.open`, `panel.close`, `tab.list`, `tab.open`, `tab.close`, `tab.reopen`, `tab.focus`, `quake.set`, `quake.shell-new`, `quake.shell-focus`, `quake.shell-close`, `zen.set`, `settings.open`, `settings.close`, `palette.set`.
  - Generic: `ui.actions` lists the shortcut actions with their class, `ui.action` runs any of 67 shortcut actions by id. Eight actions are always destructive and one depends on the focus zone.
- `session.send` pastes a prompt into a live session and submits it, but only when the agent is ready (the rule of the cross-session wake). Otherwise it returns `not_ready` and delivers nothing. It asks first when the target session runs with bypassed permissions.
- `worktree.approve` and `worktree.deny` resolve requests that wait in the human gate. Approving is always destructive, and a requester cannot approve its own request.
- Two MCP tools: `ctl` (one generic tool, `{command, args}`, `destructiveHint: false`, `openWorldHint: false`, so Codex's auto preset can call it; Nergal's own dialog is the control) and a read-only `ctl_help`. They go through the same `execute` pipeline as the CLI, with transport `mcp` in the activity log.
- A skill for agents, `src-tauri/resources/agent-skill/nergal/SKILL.md`, compiled into the binary. Nergal writes it into the user skills directories of Claude Code and Codex when agent control turns on, removes it when it turns off, and reconciles at startup. The MCP `instructions` gain a paragraph that points to `ctl_help`.
- Three extensions to the authorization pipeline of FRI-687: a precheck may mark a call destructive (used by `session.send`), `ui.action` and `tab.close` get argument-dependent rules, and `execute` takes the transport.
- Core functions without `tauri::State` for workspace create and delete validation, session create, worktree list and deny, worktree resume, and terminal search, in the pattern of `approve_worktree_core`.
- The coverage ledger of FRI-687 loses every `Pending("FRI-688")` entry. Entries of other sub-issues that this change covers move too (see Impact).

## Capabilities

### New Capabilities

None. `agent-control` is created by `agent-control-foundation`; this change builds on it.

### Modified Capabilities

- `agent-control`: ADDED requirements for the workspace, session, worktree gate, layout and `ui.action` commands, the destructive rules of the new commands, `session.send` readiness, the skill install, and the coverage of the ledger. This delta needs `agent-control-foundation` archived first.
- `nergal-mcp-server`: the annotations requirement lists `ctl` and `ctl_help`. A new requirement defines the two tools and the `instructions` paragraph.
- `agent-spawned-worktrees`: ADDED requirement that an agent with agent control on may approve or deny a gate request through `ctl`, with the self-approval refusal.
- `keyboard-shortcuts`: ADDED requirement that every shortcut action carries an agent control classification, enforced by a test.

## Impact

- Rust: `ctl/registry.rs` (new entries, a `Precheck` generalization), `ctl/mod.rs` (`execute` takes a transport, precheck may force a dialog), `ctl/authorize.rs`, `ctl/commands/{workspace,session,worktree,layout,ui_action}.rs` (new and extended), `ctl/host.rs` (`approve_request` takes edits, `resume_session`), `ctl/redact.rs` (more prompt-like argument names), `ctl/coverage.rs` (ledger entries and re-tags), `mcp/mod.rs` (tool definitions, tool routing with close watch, `instructions`), `mcp/worktree_sessions.rs` and `mcp/delivery.rs` (cores), `commands/workspaces_sessions.rs`, `commands/openspec.rs`, `commands/git.rs`, `pty.rs` (cores), new `agent_skill.rs`, `lib.rs` (startup reconcile). No new crate. No migration.
- Frontend: `lib/ctl/handlers.ts` and new handler files, `lib/ctl/frontend-commands.json`, `stores/shortcuts.ts` (extract `openPanel` from `togglePanel`), `stores/layout.ts` (a sidebar collapsed mirror atom), `components/layout/Workspace.tsx`, `components/settings/SettingsPanel.tsx` (open to a section), `stores/pendingDeletes.ts` (reused).
- Repo: `src-tauri/resources/agent-skill/nergal/SKILL.md`, `docs/architecture.md`, `docs/shortcuts.md` (a classification note, no keybinding).
- Specs: the four deltas above.
- Order: builds after `agent-control-foundation` merges. It overlaps with `agent-control-git-files` (FRI-689) and `browser-agent-tools` (FRI-691) on `ctl/registry.rs`, `ctl/coverage.rs` and the annotations table; `implementation.md` names each overlap.
- Security posture: unchanged boundary (the uid wall). New sensitive inputs get the destructive rule: env shell commands, prompts sent into sessions that run without approval, session and workspace deletion, gate approval, and directory overrides.
