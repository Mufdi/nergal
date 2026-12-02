# Implementation Plan: codex-hooks-install

> Grounded in the worktree, symbols verified 2026-12-02.

## Verified codebase facts (do not re-assume)

- `run_codex_setup` is async, reads the real home, and has no caller: `src-tauri/src/agents/codex/setup.rs:23`; re-export `src-tauri/src/agents/codex/adapter.rs:629`.
- Gaps to fix in that file: invalid JSON becomes `{}` via `unwrap_or` (`setup.rs:31`); `expect` (`:47`) and `unwrap` (`:71`) outside tests; non-array event replaced (`:68-72`); own `write_atomic` (`:142`) that does not back up; unit tests start at `:151`.
- Merge shape: `nergal_event_commands` (`setup.rs:94`) lists SessionStart, SessionEnd, PreToolUse (`pre-tool`), PostToolUse (`post-tool`), Stop (`stop`) and today UserPromptSubmit (`inject-edits`, to change to `send user-prompt`: `inject_edits` takes the global pending plan edits, `src-tauri/src/hooks/cli.rs:138-146`, `src-tauri/src/hooks/state.rs:18-21`; the server emits `hook:event` before its match (`server.rs:1553-1556`) and the frontend reacts to `user_prompt_submit` (`src/stores/hooks.ts:248-255`); the trust probe needs it, `hook_trust.rs:18`); `canonical_entry` uses matcher `"*"`, `type: command`, `async: true`.
- `nergal hook send` exits 1 on a socket failure (`src-tauri/src/main.rs:85-89`). The MCP shim recovers the session id from ancestors with `platform_proc::ancestor_env(&["NERGAL_SESSION_ID", "CLAUDE_CODE_SESSION_ID"], 8)` (`src-tauri/src/mcp/shim.rs:40-42`; `ancestor_env` refreshes every process, `platform_proc.rs:490-495`; Codex must use only `NERGAL_SESSION_ID`); `send_hook_event` reads only the env var (`cli.rs:27-34`).
- The Codex path is hard-coded as `~/.codex/hooks.json` in the transport (`src-tauri/src/agents/codex/adapter.rs:336-338`) and `CODEX_HOME` is not referenced anywhere in the repo; the trust probe goes through `codex app-server`, which honors it.
- Chain logic is unchanged: one bool per entry (`cli.rs:122`, `server.rs:1236`) and consecutive marked entries form one run (`server.rs:1283-1290`), so `claude, codex` neighbors cannot be told apart; the agent tag replaces that idea. `SessionEnd` carries no chain (`cli.rs:102-107`).
- `request_refresh` uses a static `OnceLock` and an `AppHandle` (`hook_trust.rs:291-303`), so tests cannot call it.
- The `send` subcommand ignores its label and reads the event from stdin JSON: `src-tauri/src/main.rs:34-39`, `src-tauri/src/hooks/cli.rs:18-43`.
- Claude Code flow to mirror: `setup::run` (`src-tauri/src/setup.rs:246`), `run_at` (`:250`, no-op message when unchanged, backup, save), `hooks_status` (`:282`), `hooks_status_at` (`:310`, runs the merge and checks emptiness, never writes), `HooksStatus` (`:185`), `load_settings`/`backup_settings` (`:579`, `:592`), `binary_on_path` is private (`:298` unix, `:306` windows).
- Shared atomic writer: `crate::atomic_write::write_atomic` (`src-tauri/src/atomic_write.rs:25`, creates the parent, temp file in the same directory).
- Commands: `setup_hooks` and `setup_hooks_status` (`src-tauri/src/commands/workspaces_sessions.rs:88-96`), registered at `src-tauri/src/lib.rs:587-588`.
- Trust refresh: `hook_trust::request_refresh(&AppHandle, &AgentRuntimeState)` (`src-tauri/src/agents/codex/hook_trust.rs:291`); it emits `agents:hook-trust`, which `src/stores/agent.ts` stores in `codexHookStatusAtom` (`:50`); `CodexHookNotice` reads `codexHookNoticeVisibleAtom` (`src/components/session/CodexHookNotice.tsx:4-8`).
- Dialog: `src/components/setup/HooksSetupDialog.tsx` (probe in `useEffect`, `handleConfigure`, Enter/Escape handling); mounted at `src/App.tsx:249`; pure helpers `shouldOpenHooksDialog` and `canConfigure` in `src/lib/hooksSetup.ts` with tests in `src/lib/hooksSetup.test.ts`; type `HooksStatus` at `src/lib/types.ts:296`.
- Tests for the CC side use `setup_status_tests.rs` with `apply_setup` and temp paths (`src-tauri/src/setup_status_tests.rs:1-40`).
- vitest has no jsdom: logic goes in `src/lib/hooksSetup.ts`.

## Execution order

0. `src-tauri/src/hooks/cli.rs`: add `send_hook_event_with(socket_path, input, env_sid, ancestor_lookup) -> Result<Outcome>`; check the socket exists before any ancestor walk; look up only `NERGAL_SESSION_ID`; parse `--agent <id>` from the trailing args into `nergal_agent`. `src-tauri/src/main.rs:85-89` only maps the outcome to an exit code and passes the args (`main.rs:34-39`). Tests use a non-existent temporary socket. `src-tauri/src/hooks/server.rs:727` (`handle_hook_line`, before `process_event` at `:789`/`:883`): drop events when the pure `is_foreign_agent_event(tag, session_agent)` is true, covering `hook:event` (`:1553-1556`), log writes (`:1557-1563`, `:1585-1600`), `SessionEnd` finalize (`:1622`) and `record_turn_end_owner`/`disarms_on_session_end` (`:1611-1620`). `is_top_level_chain` and `agent_chain` stay unchanged.
0b. `src-tauri/src/agents/codex/adapter.rs:335-346`: transport uses `resolve_codex_hooks_path` and drops `PermissionRequest`; update the test at `:662`.
0c. `src/stores/hooks.ts:197`: title from a pure `stopNotificationTitle(agentId)` in `src/lib/`.
1. `src-tauri/src/agents/codex/setup.rs`: add the pure `resolve_codex_hooks_path(codex_home: Option<OsString>, home: Option<PathBuf>)`, change `UserPromptSubmit` to `nergal hook send user-prompt --agent codex` and add `--agent codex` to every command, harden the merge (return `Result`, strict errors, no unwrap/expect), add `run_codex_setup_at(path)` (sync: load, merge, compare, backup, atomic write) and `codex_hooks_status_at(path, codex_on_path, nergal_on_path)`. Keep `run_codex_setup` only as a thin wrapper or remove it and its re-export (`adapter.rs:629`) if unused.
2. `src-tauri/src/setup.rs`: make `binary_on_path` `pub(crate)`.
3. `src-tauri/src/commands/workspaces_sessions.rs`: add `setup_codex_hooks_status` and `setup_codex_hooks` (the latter takes `AppHandle` and `State<AgentRuntimeState>` and calls `install_then(path, || request_refresh(...))`; the status command returns an `error` field instead of failing). Register in `lib.rs`.
4. `src/lib/types.ts` and `src/lib/hooksSetup.ts`: add `CodexHooksStatus` and pure helpers for the targets, the open decision, the Configure gate, the file paths shown, and the list of commands to invoke.
5. `src/components/setup/HooksSetupDialog.tsx`: probe both, use the helpers, per-target title, file path and backup name (replace the hard-coded copy at `:89` and `:99`), run Claude Code then Codex on Configure with per-target results, show the Codex probe `error`, show the `/hooks` hint in the toast.
6. `src/lib/codexHookNoticeCopy.ts` (new): the notice text as constants; `CodexHookNotice.tsx` renders them (copy says "relaunch Nergal to set up the Codex hooks" plus the feature-flag sentence). Dialog Configure gate: `canConfigure` returns false with no runnable target.
7. Update the spec deltas if the build reveals differences.

## Per-section plan

- Rust merge: keep `canonical_entry`, `is_nergal_entry`, `matches_canonical_shape`; change only the `UserPromptSubmit` command. Never reorder entries: the existing retain-then-push keeps positions. Check only managed events (`nergal_event_commands` keys) for non-array values. Treat a missing file as `{}` without creating the directory in the probe.
- Probe path and install path share one pure `merge(existing) -> Result<Value>` so they cannot disagree.
- Backup name: `hooks.json.bak`, written only when the file exists and the merge changes it.
- Tests (Rust): extend `setup.rs` tests and add a `setup_codex_tests.rs` using a temp directory: fresh file, user entry kept first, idempotent rerun (bytes and no `.bak`), invalid JSON and malformed `hooks`/`Stop` error with bytes unchanged, unrelated malformed event kept, probe creates nothing, probe `registered` flips when `Stop` is removed. Replace the old "normalize" tests with error tests.
- Tests (vitest): the helpers in `src/lib/hooksSetup.test.ts` for the scenarios in the `setup-wizard` delta.

## Per-phase risk

- Rust merge: changing lenient behavior to errors could block users with odd files. Mitigation: the error message names the key; the file is untouched; the dialog shows it.
- Commands: registering a command twice or forgetting `lib.rs` fails at runtime. Mitigation: `cargo check` plus a grep for both names in `lib.rs`.
- Dialog: the existing Enter and Escape behavior must stay. Mitigation: only the data flow changes; keep the key handlers as they are.
- `send` behavior: exiting 0 hides real failures for Claude Code too. Mitigation: the backend already ignores events without a session id, and the exit stays non-zero for invalid stdin JSON.
- Frozen platforms: any new std/unix seam stays out; the code is plain `std::fs` and `dirs`, so the macOS and Windows CI gates stay green.
- Code rules for the Builder: WHY-only comments, no `unwrap()`/`expect()` outside tests, English UI copy, no real machine paths in repo files (use temp directories and placeholder paths only).
