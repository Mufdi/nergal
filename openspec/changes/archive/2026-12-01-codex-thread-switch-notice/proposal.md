Linear: FRI-636

## Why

Inside a Nergal Codex session, the user can leave the session's conversation: Codex's left arrow opens its agents view, and `/new`, `/fork`, `/resume` or `/worktree` start or open another thread. Codex then works in another thread, sometimes in another directory, while Nergal's git panel, diff and ship flow keep showing the session's own worktree. The user sees no sign of it. Codex 0.172 has no switch to turn this off.

## What Changes

- Nergal detects, on Linux, when a Codex session runs turns in a thread other than its own, or in a directory outside its worktree.
- The signal: among the rollout files that the session's Codex process holds open, the most recently written root thread is the thread doing the work; its last `turn_context.cwd` is where the work happens. Nergal checks it after each Codex status change (the OSC 7501 report that FRI-632 already reads).
- The session's own thread is the thread id stored by FRI-635, not the working directory.
- A notice on the session view says what happened, with the same look as the Codex hook notice (yellow, `role="alert"`). It clears after a turn back on the session's thread inside its worktree, or when Codex exits.
- A conversation that Codex only shows read-only ("This conversation is open in another app") gets no notice: Codex writes nothing and holds no file for it, and the user cannot change anything there.
- No notice on macOS or Windows (frozen): the check reads `/proc`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: a new requirement for the thread and worktree switch notice.

## Impact

- Code: a new `src-tauri/src/agents/codex/thread_watch.rs` (classification and the Linux reader), `src-tauri/src/pty.rs` (trigger after a Codex status change), `src-tauri/src/agents/state.rs` (last state per session), a new `src/components/session/CodexThreadNotice.tsx`, its atoms in `src/stores/agent.ts`, its listener in `src/stores/hooks.ts`, and `src/components/layout/Workspace.tsx`.
- Depends on FRI-635 (`codex-thread-resume`): the stored thread id and the session process probe (`held_files`).
- Cross-platform: Linux-only reader behind `cfg(target_os = "linux")`, with a stub that reports nothing.
- No schema change. Rollback is a revert.
