## 1. Working thread and classification

- [x] 1.1 Test (Red): in `src-tauri/src/agents/codex/thread_watch.rs`, pure tests for the scenarios of "Nergal finds the thread a Codex session is working in" (newest root rollout wins; a newer subagent rollout is ignored; the last `turn_context.cwd` wins over `session_meta.cwd`, which is the fallback) and for `classify` over every scenario of "The session shows a notice while Codex works outside its thread or worktree" (other thread → `OtherThread`; cwd outside → `OutsideWorktree`; subdirectory → `Ok`; own thread inside → `Ok`; no held root rollout → `Ok`; no stored thread id → `Ok`; a worktree reached through a symlink in a tempdir → `Ok`; a `turn_context` followed by more than 256 KiB of records is still found). Use tempdir rollouts with set modification times.
- [x] 1.2 Implement `ThreadState`, `ThreadCheck`, `classify`, `last_turn_cwd` (bounded tail read), `working_thread` and `check` (Linux reader through FRI-635's `SessionProbe::held_files`; `Ok` for `Unsupported`, no state change for `Unavailable`).

## 2. Trigger and state

- [x] 2.1 Test (Red): `set_codex_thread_state` reports a change when the state differs or none was stored, and `mark_dead`, `mark_dead_if` and `forget_session` clear it (a check after a relaunch emits `ok`); `thread_check_action` returns `None` for Claude Code, `ResetOk` for a change whose current status is `None`, `Probe { recheck: true }` for working → done, and `Probe { recheck: false }` for idle → working.
- [x] 2.2 Implement the state map in `src-tauri/src/agents/state.rs`, `thread_check_action`, the per-session `ProbeRunner` requested through `spawn_blocking` (as `hook_trust.rs:291-302`), the 1.5 s recheck after a turn end, and the trigger after the `session:program-status` emit in `apply_program_reports` (`src-tauri/src/pty.rs`), emitting `session:codex-thread` only on a change; a recheck finds a `None` root status and does nothing.

## 3. Notice

- [x] 3.1 Test (Red): `CodexThreadNotice` renders with `role="alert"` and the `other_thread` copy for the active Codex session in `other_thread`, renders the `outside_worktree` copy with the cwd, and does not render for `ok`, another session's state, or a Claude Code session; `applyCodexThreadEvent` updates the map, and `clearCodexThreadOnStatus` clears a session's entry for a `session:program-status` payload with a null state.
- [x] 3.2 Implement the atoms in `src/stores/agent.ts`, the reducers and listener in `src/stores/hooks.ts`, `src/components/session/CodexThreadNotice.tsx` (same classes and icon as `CodexHookNotice`), and mount it under `CodexHookNotice` in `src/components/layout/Workspace.tsx`. Copy in neutral Spanish as written in implementation.md.

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit` and `pnpm test` all green.
- [x] 4.2 Voseo grep from CLAUDE.md on the changed `.tsx`/`.ts` files and comment audit on the diff (WHY-only); no real machine paths in versioned files.
- [ ] 4.3 Walk (deb build, Nergal restarted, FRI-635 in the build and its walk 9.4 passed): Codex session S with one completed turn. Press the left arrow in Codex, open another conversation that no other session has open, run a turn there: the notice "Codex cambió a otra conversación" appears on S. Go back to S's conversation: the notice stays until a turn runs there, then disappears.
- [ ] 4.4 Walk: in S, run `/worktree` and start a new conversation in the new checkout, run a turn: a notice appears (another conversation, or outside the worktree with the checkout path). Exit Codex: the notice disappears.
- [ ] 4.5 Walk: open in S's Codex a conversation that another Nergal Codex session has open: Codex shows it read-only and no notice appears (documented limit).
