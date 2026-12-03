## Context

Claude Code hooks install through one flow. The app probes `~/.claude/settings.json` at launch (`setup_hooks_status`). When hooks are missing, `HooksSetupDialog` opens with "Configure" and "Skip". "Configure" runs `setup_hooks`, which backs up the file, merges, and writes atomically. The user chose that exact flow for Codex.

Codex already has a merge function (`run_codex_setup`) with no caller. It also has gaps the Claude Code flow does not: it replaces invalid JSON with an empty object, replaces malformed `hooks` values, panics through `unwrap` on one path, writes on every run, and reads the real home directory with no injectable path. Hook trust reading already exists (`hook_trust.rs`) and drives `CodexHookNotice`.

Public Codex docs (checked 2026-12-02) say hooks are on by default, `hooks = false` under `[features]` turns them off, and non-managed hooks must be reviewed with `/hooks` before they run. The file format accepts `matcher`, `type`, `command`, `timeout` and `async`.

## Goals / Non-Goals

**Goals:**
- Install the six Nergal Codex hooks after explicit consent, through the existing launch dialog.
- Match the Claude Code safety: error on bad files, backup, no-op rerun.
- Show the result through the existing hook-trust status and notice.

**Non-Goals:**
- No auto-write without consent.
- No uninstall (the Claude Code flow has none).
- No edit of Codex's `config.toml` and no trust grant (existing requirement).
- No new Settings section.

## Decisions

### 1. Extend the launch dialog instead of adding a Settings action

The dialog gains a Codex target. One "Configure" installs every target that needs it. Alternative: a button in Settings → Agents. Rejected: Claude Code has no such button, and the user asked for the same place and consent model. Trade-off: after "Skip" the user waits for the next launch, as with Claude Code.

### 2. Mirror the command pair

`setup_codex_hooks_status` (read-only) and `setup_codex_hooks` mirror the Claude Code pair. Both are sync and take an injectable path in an inner `*_at` function. The status command never fails for a bad file: it returns an `error` field so the dialog can show it. The install is `install_then(path, on_success)`; the command passes `request_refresh` as `on_success`. The path comes from the pure `resolve_codex_hooks_path(codex_home, home)`, shared by the transport and the install, so tests never touch the environment. Alternative: reuse `setup_hooks` with an agent argument. Rejected: the two files have different merge rules, and separate commands keep the existing probe contract and its tests untouched.

### 3. Make the Codex merge as strict as the Claude Code merge

The merge fails on invalid JSON, non-object root, non-object `hooks`, and non-array Nergal event values. Only events Nergal manages are inspected. Alternative: keep the lenient replace. Rejected: it destroys user data, and "never trample user hooks" is a hard requirement. This changes the old "normalize malformed hooks" scenario; the spec delta records it.

### 4. `registered` means "the merge is a no-op"

The probe runs the merge on the parsed file and compares the result with the input. The same function decides whether the install writes. This is the Claude Code rule (`apply_setup(...).is_empty()`), so probe and install cannot disagree. A missing file counts as not registered and creates nothing.

### 5. Trust and feature flag stay with the existing status

After a successful install the command calls `request_refresh`. The probe result flows to `codexHookStatusAtom` and the notice. Hooks are on by default in Codex, so Nergal does not edit `config.toml`. When the feature is off, `hook_trust` already reports `needs_attention`, and the notice now says how to turn it on. Alternative: write `config.toml`. Rejected: Nergal never writes Codex config today, and the flag is on by default.

### 6. Per-target dialog state

The dialog waits for both probes (`allSettled`) and keeps one result per target (idle, ok, error message). "Configure" runs Claude Code, then Codex, and continues after a failure. A retry skips targets that already succeeded. Alternative: all-or-nothing. Rejected: it would repeat a successful write and hide partial success. A pure helper owns this logic so vitest can test it.

### 7. Make `nergal hook send` safe for global hooks

`send` exits 0 silently when the socket is missing or the connection is refused, or when no session id exists. When the variable is absent and the socket exists, it recovers `NERGAL_SESSION_ID` (that key only) with `platform_proc::ancestor_env`; the socket check comes first because the walk refreshes every process. The logic is `send_hook_event_with(...)`, and `main` only maps the outcome to an exit code. Alternative: a conditional wrapper like Claude Code's. Rejected: Codex has no equivalent flow and the wrapper is a user-installed script.

### 8. Tag the agent and drop foreign events

The command carries `--agent codex` (the existing `codex-adapter` scenario already uses that form). `send` adds `nergal_agent` to the payload. `handle_hook_line` drops, before `process_event`, any event whose tag differs from the session row's agent, through the pure `is_foreign_agent_event`. The drop covers `hook:event`, the session log, `SessionEnd` finalize and disarm, and turn state, because a `top_level` flag does not gate those. Alternative: count `codex` processes in `agent_chain`. Rejected: the wire format has one bool per entry, so `claude` and `codex` neighbors merge into one run, and an npm install adds a wrapper plus a native process that would look nested. Accepted limit: a Codex run nested in a Codex session carries the same tag and is not detected. The commands are fixed before the first install, so there is no re-approval cost.

### 9. PermissionRequest stays out

Codex supports `PermissionRequest`, but the existing ask:user flow needs a blocking `ask-user` hook that Nergal does not install for Codex. The declared transport list drops it so the list equals the installed set. The older PermissionRequest to ask:user requirement is REMOVED in this change, because nothing installs the hook it needs.

### 10. Gate the Codex target on a codex binary

A user without Codex should never see a Codex prompt. The probe returns `codex_installed` from `which::which("codex")`, injectable in the inner function for tests. The `binary_on_path` rule for `nergal` is shared with the Claude Code probe.

```mermaid
flowchart TD
  A[App launch] --> B[setup_hooks_status]
  A --> C[setup_codex_hooks_status]
  B --> D{any target needs setup?}
  C --> D
  D -- no --> E[no dialog]
  D -- yes --> F[Dialog: Configure / Skip]
  F -- Configure --> G[setup_hooks and/or setup_codex_hooks]
  G --> H[backup, merge, atomic write]
  H --> I[request_refresh hook trust]
  I --> J[CodexHookNotice: approve with /hooks]
```

## Risks / Trade-offs

- [`inject-edits` on Codex would consume and drop pending Claude Code plan edits] → Codex `UserPromptSubmit` runs `nergal hook send user-prompt --agent codex`. The trust probe still sees the busy-signal hook. The server still emits `hook:event` for it, so the frontend clears `pendingAttention` and `pendingAsks` and adds an activity (`src/stores/hooks.ts:248-255`). That is new for Codex and wanted; a walk step confirms it. Nobody has trusted hashes yet, because the runner had no caller, so the change costs no re-approval.
- [Trust may key on command text or on the entry position] → The canonical commands stay fixed, and the merge never reorders or prunes entries except obsolete Nergal ones. A later change to either invalidates trust and needs `/hooks` re-approval.
- [Global Codex hooks fire in every Codex run, with Nergal closed or in internal `codex exec`] → `nergal hook send` exits 0 silently without a socket or session id (decision 7).
- [Codex may sanitize the hook environment and drop `NERGAL_SESSION_ID`] → `send` reuses the MCP shim's ancestor-environment fallback (decision 7). A walk step confirms events arrive.
- [`hooks/list` may return no hooks when the feature is off] → Then the status is `unknown` and the notice stays hidden, so the `[features]` hint may never show. Walk check 4.8 settles this; the hint stays only as far as it can display.
- [Codex `Stop` reaches the frontend with Claude copy] → The stop notification title comes from the session agent (`Codex stopped`); a walk step checks it.
- [Nested agents: a `codex exec` run from a Claude Code session inherits `NERGAL_SESSION_ID` and would write the host session's conversation id and turn state] → Commands carry `--agent codex`; the server drops any event whose tag differs from the session's agent before processing (decision 8). A Codex nested in a Codex session is an accepted limit.
- [Install rewrites the whole `hooks.json` with `serde_json` (no `preserve_order`)] → Object keys may come back in alphabetical order, so the user's file diff can be noisy. Array order and semantics are kept, and the `.bak` keeps the original bytes.
- [A nested `claude -p` inside a Codex session] → Claude Code hooks carry no agent tag, so the server cannot tell them from the host's. Accepted limit, alongside Codex-in-Codex.
- [GNOME launch hides shell-defined `CODEX_HOME` from Nergal] → Install, probe and trust read use Nergal's own environment, so they may target `~/.codex` while Codex reads another directory. Documented limitation; the notice and `/hooks` then show nothing. Users set `CODEX_HOME` in a place the desktop session sees.
- [`CODEX_HOME` set] → Install and probe both resolve `$CODEX_HOME/hooks.json`, which `codex app-server` also honors.
- [Nergal binary missing from PATH] → "Configure" is disabled, the same as Claude Code.
- [User edited a Nergal entry by hand] → The merge removes non-canonical Nergal entries and re-adds the canonical one; the backup keeps the old bytes.

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- A Codex prompt clears a pending attention marker and adds an activity: no test or walk row covers the clearing. Accepted because a stale attention marker clears on the next turn and the activity entry is cosmetic.
- Order of the foreign-event drop before `record_turn_end_owner` and `process_event` in `handle_hook_line` (a `codex exec` run leaves the Claude Code resume id, turn state, log and idle state unchanged): only the drop decision is tested, not the call order. Accepted because the drop is the first statement of the handler and the nested-agent case is rare.
- Old 5.8, notice behavior with the Codex hooks feature turned off, and no hook error with Nergal closed: edge case outside daily use. The notice itself is covered by the approved walk rows.
