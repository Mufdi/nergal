Linear: FRI-652

## Why

Nergal can already read whether Codex trusts its hooks, but it never installs them. `run_codex_setup` merges Nergal's entries into the Codex hooks file, yet nothing calls it. Without the hooks, Codex sessions send no `Stop` or `PostToolUse` events. The `codex-adapter` spec requires an install path that does not exist.

The user decided on 2026-12-02 that Nergal installs the hooks only after an explicit user action. The user also asked that Codex follow the Claude Code flow exactly: same dialog, same consent, same status reporting.

## What Changes

- The launch hooks dialog (`HooksSetupDialog`) also covers Codex. It opens when Codex is installed and its hooks are missing or out of date, and "Configure" installs them. "Skip" lasts one launch, as it does for Claude Code.
- Two new Tauri commands mirror `setup_hooks_status` and `setup_hooks`: a read-only Codex probe and a Codex install.
- Codex install gets the same safety as the Claude Code install: an error on invalid JSON (today it silently replaces the file), a `.bak` backup, no write when nothing changes, and an injectable path for tests.
- **BREAKING** (internal): a malformed `hooks` value in the Codex file now fails the install. Before, the install replaced it. This matches the Claude Code behavior and protects user data.
- After a successful install, Nergal refreshes the existing hook-trust status. The existing Codex notice then tells the user to approve the hooks with `/hooks`. The notice also explains how to turn the hooks feature back on if it is off.
- Nergal does not write Codex's `config.toml`. There is no uninstall, because the Claude Code flow has none.
- Unblocks FRI-651 (Codex plan in Tasks) and the Codex half of FRI-642 (`/rename` after the first turn). Both need `Stop` and `PostToolUse` events from Codex.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: the `setup_agent('codex')` requirement becomes the consented Codex hooks install with probe, backup, no-op rerun and safe failure on malformed files. The hook-trust notice gains the feature-flag hint.
- `setup-wizard`: the launch dialog covers Codex as well as Claude Code.

## Impact

- Rust: `src-tauri/src/agents/codex/setup.rs`, `src-tauri/src/setup.rs` (expose the PATH check), `src-tauri/src/commands/workspaces_sessions.rs`, `src-tauri/src/lib.rs` (register commands).
- Frontend: `src/components/setup/HooksSetupDialog.tsx`, `src/lib/hooksSetup.ts`, `src/lib/types.ts`, `src/components/session/CodexHookNotice.tsx`.
- Writes `~/.codex/hooks.json` outside the repo, only after the user activates "Configure". Risk tier: medium.
