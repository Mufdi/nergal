# Implementation Plan: codex-thread-switch-notice

> Grounded in the worktree branch `mufdidev/fri-635-codex-resume` (FRI-632 merged), symbols verified 2026-12-01. Builds on `codex-thread-resume` (FRI-635), which must land first. Codex facts from openai/codex `rust-v0.172.0`, read from source. `S/` = `src-tauri/src/`.

## Verified codebase facts (do not re-assume)

- Codex root status: `apply_program_reports` (`S/pty.rs:353-413`) applies each OSC 7501 report. A Codex report counts only while the Codex binary leads the foreground group (`unsolicited_report_trusted`, `S/pty.rs:216-227`); a clear report always applies (`clears_status`, 209-211). After `agents.apply_program_status(..)` returns a change (399-401), it records the turn owner and emits `session:program-status` (405-408). This is the trigger point; it runs on the PTY reader path, so the check must go off-thread.
- `agents.resolve(session_id)` gives the agent id (`S/agents/state.rs`), as used at `S/pty.rs:382`.
- Session directory: `resolve_session_cwd(db, session_id)` (`S/commands/shared.rs:58-76`) returns the worktree path, or the workspace repo path for a session without one. Every git command uses it.
- Single flight: `ProbeRunner` (`S/agents/codex/hook_trust.rs:223-272`) runs a job and folds requests that arrive during a run into one rerun.
- Process files: FRI-635 adds `platform_proc::held_files` and the `SessionProbe::held_files(session)` over the session's agent PTY tree (shell pid → descendants → `/proc/<pid>/fd`), returning `HeldFiles::{Held(paths), Unavailable, Unsupported}` (`Unsupported` off Linux). FRI-635 also stores the thread id in `agent_internal_session_id` and adds the first-line `session_meta` parser (`SessionMetaInfo`, with `is_root`) in `S/agents/codex/rollout_resolver.rs`.
- Frontend pattern: `CodexHookNotice` (`src/components/session/CodexHookNotice.tsx:7-52`, `role="alert"`, classes `border-yellow-500/30 bg-yellow-500/10 text-yellow-400`, `AlertTriangle`), mounted at `src/components/layout/Workspace.tsx:390`; its visibility atom checks the active session's agent (`src/stores/agent.ts:49-55`). Event listeners for session status live in `src/stores/hooks.ts:238-243`.
- Codex (source): the TUI never calls `set_current_dir`; the working directory is per-thread config (`codex-rs/tui/src/app/working_directory.rs`), so `/proc/<pid>/cwd` never changes. Opening a thread that another process owns fails `thread/resume` with an active-writer error and falls back to a read-only replay (`codex-rs/tui/src/app/thread_attachment.rs:208-270`); nothing is written or held for it. A thread Codex loads for writing keeps its rollout open for appends (`codex-rs/rollout/src/recorder.rs` `JsonlWriter`) and writes a `turn_context` record (with `cwd`) per turn.

## Signal choice

| Candidate | Verdict |
|---|---|
| `/proc/<pid>/cwd` of the Codex leader | Rejected: Codex never changes its process directory. |
| `session_meta`/`turn_context` cwd of the bound thread only | Rejected alone: it misses a switch to another thread. Kept for the worktree check of the working thread. |
| Writer-lock files (`thread-writer-locks/<id>.lock`) held by the process | Rejected: they show loaded threads, not the active one; a thread left behind can stay loaded, so the notice could never clear. |
| Hook payload `session_id` | Rejected: Codex may run no hooks (untrusted hooks are dropped). |
| Newest-written root rollout among the files the session's process tree holds open | Chosen: exact attribution to the session's process; it moves exactly when a turn writes, which is when work can land outside the worktree. |

Known limit: a read-only view of a conversation owned by another Codex process leaves no trace outside Codex, and the user cannot change files there. It shows no notice. A notice set by a turn elsewhere clears at the next turn back on the session's thread, or when Codex exits.

## Execution order

1. `S/agents/codex/thread_watch.rs` (new): pure `classify` and `last_turn_cwd`; the Linux reader.
2. `S/agents/state.rs`: last state per session, cleared with the live entry.
3. `S/pty.rs`: trigger after a Codex status change, through a per-session `ProbeRunner` on a blocking task.
4. `src/stores/agent.ts` (atoms), `src/stores/hooks.ts` (listener, next to `session:program-status`), `src/components/session/CodexThreadNotice.tsx`, `src/components/layout/Workspace.tsx`.

## Plan

- `thread_watch.rs`:
  - `pub enum ThreadState { Ok, OtherThread, OutsideWorktree }` and `pub struct ThreadCheck { state, cwd: Option<PathBuf> }`.
  - `classify(bound: Option<&str>, working: Option<(&str, &Path)>, session_dir: &Path) -> ThreadCheck` (pure): no bound id or no working thread → `Ok`; id differs → `OtherThread`; cwd not equal to or below `session_dir` → `OutsideWorktree`; else `Ok`. Both paths go through `std::fs::canonicalize` (lexical fallback when it fails) before `Path::starts_with`, because the DB path may pass through a symlink while Codex reports its real cwd.
  - `last_turn_cwd(path) -> Option<PathBuf>`: read backwards in 256 KiB chunks, up to 8 MiB, scanning lines from the end for `type == "turn_context"`, and return `payload.cwd`; fall back to the `session_meta` cwd. Tool outputs of one turn can exceed one chunk.
  - `working_thread(held: &[PathBuf]) -> Option<(String, PathBuf)>`: keep `rollout-*.jsonl` files whose first line is a root `session_meta`; pick the newest mtime; return its id and `last_turn_cwd`.
  - `check(session_id, probe, db) -> Option<ThreadCheck>`: `held_files` (`Unsupported` → `Ok`; `Unavailable` → `None`, the previous state stays), `working_thread`, bound id from the session row, `resolve_session_cwd`, `classify`.
- Pure seam `thread_check_action(agent: Option<&AgentId>, change: &StatusChange) -> Option<ThreadAction>` with `ThreadAction::{ResetOk, Probe { recheck: bool }}`: Claude Code → `None`; `change.current` is `None` (a clear report on exit; also for an unresolved agent) → `ResetOk` without a probe, because the exiting process may still hold its files (the PTY EOF clear does not pass through `apply_program_reports`; `mark_dead_if` and the frontend listener cover it); otherwise `Probe`, with `recheck` true when `turn_ended(change)` (`S/pty.rs:251`).
- `state.rs`: `codex_thread_state: DashMap<String, ThreadState>`; a per-session epoch (own map, bumped by `reset_codex_thread_state`, `mark_dead` and a matching `mark_dead_if`) lets `set_codex_thread_state_at(session, epoch, state)` drop a probe that started before a reset or teardown; `set_codex_thread_state(session, state) -> bool` returns true when it changed or no state was stored, so the first result after a relaunch always reaches the frontend; removed in `mark_dead`, `mark_dead_if` and `forget_session`, which also drops the session's runner.
- `pty.rs`: in `apply_program_reports`, after the `session:program-status` emit, apply `thread_check_action`. `ResetOk` sets the state and emits at once. `Probe` follows the `hook_trust.rs:291-302` pattern: get or create the session's `ProbeRunner` (its job first returns when the session's root status is `None`, so a late recheck cannot undo a `ResetOk`; then it calls `check` synchronously and emits `session:codex-thread { session_id, state, cwd }` when the state changed), then `tauri::async_runtime::spawn_blocking(move || runner.request())`. With `recheck`, the same request is repeated once 1.5 s later (Codex writes the rollout through an async writer task, so the turn-end report can arrive before the last records are on disk).
- The EOF path that clears the root status (`S/pty.rs:1179-1187`) emits `session:program-status` with a null state; the frontend listener also clears that session's `codex-thread` entry on it.
- Frontend: `codexThreadStateAtom: Record<sessionId, { state, cwd }>` and `codexThreadNoticeAtom` (active session is Codex and state not `ok`); listener on `session:codex-thread` in `src/stores/hooks.ts`, through pure reducers `applyCodexThreadEvent(prev, payload)` and `clearCodexThreadOnStatus(prev, payload)` (as `applyProgramStatus`); `CodexThreadNotice` mounted under `CodexHookNotice`. Copy (English, like the rest of the app UI):
  - `other_thread`: "Codex switched to another conversation. Go back to the original one; this notice clears on your next turn there."
  - `outside_worktree`: "Codex is working in {cwd}, outside this session's worktree. The git panel does not show those changes."

## Per-phase risk

- [Check cost] → it runs only after a Codex status change, at most one at a time per session, on a blocking task; it reads the first line of each held rollout, and reads one file backwards from its end, up to 8 MiB, stopping at the first `turn_context`.
- [A subagent writes last at the turn end] → subagent rollouts are filtered by `parent_thread_id`.
- [Status change before the turn's records are flushed] → a turn end schedules a second check 1.5 s later; the walk logs the mtimes seen at debug level.
- [FRI-635's assumption that Codex keeps its rollout open fails] → this notice would never appear. The FRI-635 walk (its task 9.4) gates this walk.
- [Copy drift into voseo] → the copy is fixed above; the frontend test pins both strings; run the voseo grep from CLAUDE.md on the diff.
- [FRI-635 not merged first] → this change uses its probe, parser and stored thread id; build it on top of FRI-635.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit`, `pnpm test`.
- Walk: tasks.md group 4.
