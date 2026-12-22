Linear: FRI-690 (parent FRI-679)

## Why

After `agent-control-foundation` (FRI-687) and its siblings FRI-688 and FRI-689 (built) and FRI-691 (phase 1 and 2 planned), an agent can control sessions, layout, git, files and the browser. It still cannot reach the integrations and the settings that remain: Linear, Obsidian, the scratchpad, cross-session history, AI summaries, keymap, custom themes, agent defaults, hook setup, the updater and the provider status. FRI-679 promises that an agent controls all of Nergal from the CLI. This change covers the rest and closes the coverage ledger, with a test that the ledger holds no `pending` entry. It is sub-issue 4 of FRI-679.

Ceremony: **deep**. Size is XL: it delivers as three sub-issues of size L or smaller (A: foundation, settings, frontend executors and the small domains; B: scratchpad, summaries, Obsidian and cross-session; C: Linear and the ledger closure). The change adds 102 commands across the daemon, the keyring, the network, the vault filesystem and the frontend stores. It also changes how Linear writes are authorized under agent control.

Decisions of the user (2026-12-13): a Linear write that today needs the human closure token is treated like any other destructive ctl action. With free mode off, the one-click ctl confirmation replaces the token. With free mode on, it runs with no confirmation. Outside ctl, the Linear MCP path keeps the closure-token flow unchanged.

## What Changes

- 102 new commands in the registry of FRI-687, each with a destructive rule (full table in `design.md`):
  - Linear (35): workspace management (the legacy single-key commands stay GUI-only), sync, teams, issues, session binding, send an issue as a prompt, spawn a worktree with an issue, state, assignee, cycle, duplicate, closed-out markers, comment, close-out, vault notes.
  - Obsidian (14), scratchpad (9), AI summaries (5), agents (5), hook setup (3), updater and diagnostics (6), provider status (1), remaining browser panel commands (4), cross-session history (9), keymap (4), custom themes (3), notification history (2), session cost and worktree status (2).
- Linear `linear.comment` and `linear.close-out` are always destructive. They request and spend the closure token inside one call, so the token never reaches the agent and the confirmation dialog is the only human step. The ledger rows of the three token commands point at these two commands.
- Every remaining non-frozen setting is either on the `settings.set` allowlist or on `NOT_SETTABLE` with a reason and a pointer to the command that owns it. A test walks `Config::default()` and fails on a leaf that is in neither. The allowlist gains per-key range checks, a safe-value list, and and safe values; `default_agent` keeps the existing check that returns `invalid_args`.
- `keymap.set` checks the same collision, reserved-combo and locked-shortcut rules as the Settings keymap editor and returns `keymap_collision` with the conflicting action's id.
- The summaries API key never appears in the activity log, in a confirmation dialog, in `settings.get` or in any command result. Secrets are masked in dialogs too (a gap in FRI-687: `confirm_args` cuts long text but does not mask secrets; a per-command `confirm_args_for` closes it). A comment, a vault body and a scratchpad replace are shown whole in the dialog through the existing block detail line.
- Network, keyring, subprocess and `/proc` work runs on the pools and executor of FRI-688 and FRI-689, so a started effect finishes even when the caller leaves; mutations refresh the open UI through `ctl:domain-changed`.
- The coverage ledger loses every `Pending("FRI-690")` entry and takes the nine `cross_session_*` history entries that FRI-688 re-tags, 103 Tauri rows in all at the time of this revision (the tenth `cross_session_set_enabled` returns to `settings.set`). The coverage rows of the browser child webview commands are `NotAgentFacing` rows from FRI-691. A new test, `ledger_has_no_pending_entries`, fails while any entry is `pending`.

## Capabilities

### New Capabilities

None. `agent-control` comes from `agent-control-foundation`.

### Modified Capabilities

- `agent-control`: ADDED requirements for the integration, scratchpad, summary, agent, hook, updater, provider, cross-session, keymap, theme and notification commands, the destructive table, secret masking in dialogs and results, vault access rules, the complete settings allowlist and the closed ledger. MODIFIED: "Settings commands" (the allowlist is now complete, `keymap_overrides` is redirected to `keymap.set`) and "Coverage ledger" (no `pending` entries). The delta needs `agent-control-foundation` archived first.
- `linear-writeback`: ADDED requirement that an agent under agent control posts a comment or closes out through one confirmation that replaces the closure token, and that the MCP path is unchanged.
- `keyboard-shortcuts`: ADDED requirement that one validator serves the Settings keymap editor and `keymap.set`.
- `cross-session-messaging`: ADDED requirement that history reads and clearing are available through ctl, while the MCP tools stay scoped to the caller.

## Impact

- Rust: new `src-tauri/src/ctl/commands/integrations/` (one file per domain, a `REGISTRY` slice and a `dispatch`), new `integrations/ports.rs` (seams for Linear, HTTP, processes and the keyring), `ctl/commands/settable.rs` and `settings.rs` (range, safe values, validators, the full allowlist), `ctl/redact.rs` (per-command dialog masking, a text mask, a multi-line escape), `ctl/commands/common.rs` (a multi-line detail line), `ctl/registry.rs` and `ctl/coverage.rs` (shared with FRI-688, FRI-689, FRI-691), `ctl/mod.rs` (the dialog uses masked arguments, one dispatch arm), cores extracted without `tauri::State` from `linear/mod.rs`, `linear/closure.rs`, `commands/obsidian.rs`, `scratchpad/commands.rs`, `mcp/summary/mod.rs`, `mcp/messaging.rs`, `commands/workspaces_sessions.rs`, `commands/tasks_costs.rs`, `commands/git.rs`, `updater.rs`, `feeds.rs`, `browser.rs`, `setup.rs`. No new crate. No migration.
- Frontend: new `src/lib/ctl/keymapHandlers.ts`, `appearanceHandlers.ts`, `notificationHandlers.ts`, `lib/ctl/handlers.ts` and `frontend-commands.json`, `lib/keymap.ts` (`validateCombo` returns the clash id), `lib/ctl/frontend-reasons.json` (more passthrough reasons), `lib/ctl/domainRefresh.ts`, `components/settings/KeymapSection.tsx` (uses the structured result).
- Repo docs: `docs/architecture.md`, `docs/shortcuts.md` (one note on `keymap.set`).
- Specs: the four deltas above.
- Order: builds last on the integrated branch, after FRI-687, FRI-688, FRI-689 and FRI-691 (both phases), because the closing test needs every sibling ledger resolved. Overlap with them is on `ctl/registry.rs`, `ctl/coverage.rs`, `ctl/authorize.rs`, `ctl/redact.rs` and `ctl/mod.rs`; `implementation.md` names each.
- Security posture: the uid wall is unchanged. New sensitive inputs get the destructive rule: credentials, hook installs, vault root changes, file writes into the vault, history deletion, process kills, update downloads, and data egress to a summary endpoint.
