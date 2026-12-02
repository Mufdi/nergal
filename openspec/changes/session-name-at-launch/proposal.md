Linear: FRI-642

## Why

A new Claude Code or Codex session starts without the name Nergal shows in the sidebar. The user must run `/rename` by hand to make the agent's own title match. Claude Code 2.1.334 has a `--name` flag, so Nergal can set the name at launch. Codex (0.172, and the installed 0.173) has no such flag.

## What Changes

- Claude Code: every launch, fresh and resume, passes one arg `--name=<session name>` before the `--` prompt separator. Nergal reads the name from the database at spawn time, so a rename made while the session was dead applies on resume.
- Claude Code: the name loses control characters and surrounding whitespace. An empty result adds no flag.
- Launch command: the POSIX quoter becomes a whitelist: only `[A-Za-z0-9_./:@%+,=-]` passes unquoted, so a name cannot glob, expand or comment out the command line.
- Codex: a fresh launch sends `/rename <name>` after the session's first completed turn (the Codex `Stop` hook). It goes through the existing idle-delivery path used for cross-session messages: bracketed paste, settled submit, per-session in-flight marker, retry at the next `Stop`. Nergal never pastes into a session that has not completed a turn.
- Codex: Nergal sends the rename only when the input box is empty, approximated as "the last input Nergal forwarded to that PTY was Enter". Otherwise it keeps the rename pending and retries at the next `Stop`.
- Codex: the rename waits while the input box is not empty, while another paste is in flight, or while the session is not ready. It then retries at the next `Stop`.
- Codex: a manual rename through the backend disarms the pending rename.
- Codex: a resume sends the rename only when one is pending. A rename is pending when the user renamed the session while it was not live, or while it was live but the delivery was blocked. The pending flag lives in the database (new column `sessions.codex_rename_pending`), so it survives a Nergal restart. A resume of a pending session arms the rename like a fresh launch (first completed turn, empty draft, all existing guards). A confirmed delivery clears the flag; closing the PTY keeps it. A resume without the flag sends nothing. A launch sends the rename at most once.
- Claude Code never sets the flag: it passes `--name` on every launch, resume included.
- Accepted limit: when Codex does not trust Nergal's hooks, no `Stop` arrives and no rename happens. The user renames by hand, as today.
- Codex manual rename: the sidebar rename of a live Codex session no longer writes `/rename <name>\r` raw, because Codex treats that fast write as a paste and leaves the text in the composer (user spike, 2026-12-02). The backend `rename_session` delivers it through the same path as the launch rename: paste, then a separate settled submit. The Claude Code manual rename does not change.
- Dependency: FRI-652 (codex-hooks-install) installs the Codex hooks. The launch rename needs its `Stop` hook to arrive, so it does nothing until FRI-652 lands or the user trusts the hooks.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cc-adapter`: the requirement "CC adapter spawns claude binary with current behavior" gains `--name=<session name>` on every launch. The fresh-start scenario no longer asserts `args: []` when a name exists.
- `codex-adapter`: adds a requirement for the rename after the first completed turn, with the empty-draft guard.

## Impact

- Rust plus one small frontend change in `Sidebar.tsx` (skip the raw write for Codex). One database migration: `035_codex_rename_pending.sql`, `sessions.codex_rename_pending INTEGER NOT NULL DEFAULT 0`.
- Walk fix: renaming a Codex session that is not live changed only Nergal's name; the Codex thread title stayed the same after resume.
- `src-tauri/src/agents/mod.rs`: `SpawnContext` gains `session_name`. 16 literal constructions update.
- `src-tauri/src/agents/claude_code/adapter.rs`: new pure helper for the name args.
- `src-tauri/src/pty.rs`: reads the name at spawn, extends the POSIX quoter, tracks draft state at the input choke points, arms the Codex rename, and adds `*_inner` seams for tests.
- `src-tauri/src/mcp/delivery.rs`: new `drain_launch_rename` and a defaulted `draft_clean` on `SessionDelivery`.
- `src-tauri/src/agents/state.rs`: a lock-free `launch_renames` map.
- `src-tauri/src/hooks/server.rs`: the `Stop` handler notes the `Stop` and calls `drain_launch_rename` after the existing drains.
- New pure module for the rename state and input classifiers, with unit tests.
- Tier S, ceremony standard, risk low.
