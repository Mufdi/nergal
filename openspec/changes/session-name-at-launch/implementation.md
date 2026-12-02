# Implementation Plan: session-name-at-launch

> Grounded in current codebase, symbols verified 2026-12-02. Behaviour (not just symbol existence) verified for the load-bearing claims below. Paths are relative to `src-tauri/src/`.

## Verified codebase facts (do not re-assume)

- `SpawnContext` is at `agents/mod.rs:285-304` with fields `session_id, cwd, resume_from, initial_prompt, injected_context, launch_options`. It has no name field. It is built literally in 16 places: `claude_code/adapter.rs` (8 tests), `pi/adapter.rs`, `opencode/adapter.rs` (3), `codex/adapter_launch_tests.rs`, `codex/adapter.rs` (1), `agents/launch_env_agree_tests.rs`, and `pty.rs:1731`. Find all with a grep for `SpawnContext {`.
- CC `spawn` is `agents/claude_code/adapter.rs:205`. `args` starts as `cc_resume_args(ctx.resume_from)` (`adapter.rs:96-102`, returns an empty vec for `None` and for `"continue"`). Permission flags and `--append-system-prompt-file` follow. The prompt is NOT in `args`: the PTY layer adds it after `--`.
- `build_launch_command` (`pty.rs:809`) renders each arg with `posix_maybe_quote` on the POSIX branch, `ps_maybe_quote` on PowerShell (`pty.rs:1153`) and `cmd_maybe_quote` on cmd (`pty.rs:1174`). `posix_quote` is `pty.rs:1113`; `posix_maybe_quote` is `pty.rs:1119`: a blacklist of whitespace and `" ' $ ` \ & ; | ( ) < >`, to become a whitelist.
- `start_claude_session` (`pty.rs:1557`) takes `resume: Option<String>`. It reads the session row with `db.lock()...find_session(&session_id)` for `launch_options` right before building `SpawnContext` (`pty.rs:1722-1731`). The row's `name` is `Session.name` (`models.rs:52-55`).
- `PtyManager` (`pty.rs:139`) holds `aux_line_trackers: Mutex<HashMap<String, AuxLineTracker>>`; its constructor `PtyManager::new` is at `pty.rs:608-617`. A new map field belongs there.
- Input choke points in `pty.rs`: `write_session_data` (`:2292`, used by `write_to_session_pty`), `terminal_paste` (`:2500`), `paste_to_session` (`:2633`), `submit_to_session` (`:2658`), `paste_and_submit_settled` (`:2684`, 250 ms settle, `pub(crate)`, needs an `AppHandle`), `terminal_input` (`:2710`). `terminal_input` receives a `TerminalKeyEvent` with `code`, `shift`, `ctrl`, `alt`, `meta`. It writes Shift+Enter as `\n` (`pty.rs:2761-2771`) and sends every other key through wezterm's encoder, so the bytes are not visible: classify from the event, not from bytes.
- The sidebar manual rename (`Sidebar.tsx:253-260`) is a raw write ending in `write_session_data` (`pty.rs:2292`). It stays unchanged for Claude Code and Pi; for Codex it is replaced by the `rename_session` backend path (`deliver_rename`).
- The `Stop` drains are at `hooks/server.rs:1519-1551`. `drain_idle` (`mcp/delivery.rs`, `try_mark_in_flight` at `:327`) and `drain_worktree_outcomes` (`mcp/worktree_sessions.rs:569-597`) both take `try_mark_in_flight` before pasting and clear it in the `on_settled` callback or on a paste error. `wake_idle` (trait `mcp/delivery.rs`, `AppBridge` impl at `:92-113`) pastes its `note` verbatim with `paste_to_session(.., false)`, then submits after 250 ms and calls `on_settled(ok)`. The cross-session wrapper text is built by `drain_idle` (`wake_note`), not by `wake_idle`. `ready_for_wake` is `mcp/delivery.rs:118` and does NOT read the in-flight set.
- `AgentRuntimeState` (`agents/state.rs:112`) holds `DashMap`s and `live_pty(session_id)` (`:317`) returns the live `pty_id`. `start_claude_session` defines the local `pty_id` at `pty.rs:1583`. `dashmap = "6"` is already a dependency.
- Existing test seams: `MockDelivery` in `mcp/delivery.rs` `test_support` (captures `on_settled`, counts pastes, `set_ready`), and the captured-writer harness in `pty_deliver_prompt_tests.rs:28-65`. The crate has no `tauri::test` (commands needing `AppHandle` or `State` cannot be invoked in tests).
- `terminal_scroll` (`pty.rs:2801`) writes arrow keys on the alt screen; `terminal_mouse_button` (`pty.rs:2854`) writes mouse reports. Both can change the Codex input box.
- `rename_session` is a Tauri command at `commands/workspaces_sessions.rs:755` taking only `State<SharedDb>`; disarming needs `State<AgentRuntimeState>` added.
- Aux shells use session ids containing `::` and are out of scope. `paste_to_session` and `submit_to_session` already reject them. `terminal_input` and `terminal_paste` serve both kinds, so the gate call must skip ids containing `::`.
- PTY teardown: `kill_session_pty_inner` (`pty.rs:2419`) removes the session from `session_ptys`. The gate entry must be removed there.
- `process_event` is at `hooks/server.rs:1379` with `app: &AppHandle`, `event`, `db`, `nergal_session_id: Option<&str>` and `top_level: bool`. The `Stop` branch that captures background tasks is at `hooks/server.rs:1401-1420`. The cross-session drain on `Stop` is at `hooks/server.rs:1519-1535`. `app.try_state::<crate::pty::PtyManager>()` is the established way to reach the manager (`hooks/server.rs:539`).
- Codex `Stop` reaches `process_event` as `HookEvent::Stop` through the installed hook `nergal hook send stop` (`agents/codex/setup.rs:102`). Without hook trust no event arrives.
- `rename_session` (`commands/workspaces_sessions.rs:755`) writes only the database row. Spawn re-reads the row, so a resume sees the current name.
- Pending-rename revision (FRI-642 walk fix, verified 2026-12-02 in the batch worktree):
  - `rename_session_inner` is at `commands/workspaces_sessions.rs:791`: DB write, `disarm_launch_rename`, then for Codex a live check and `deliver_rename`, re-arming on failure. For a non-live session it returns before any delivery.
  - `deliver_rename` is at `mcp/delivery.rs:316`; its `on_settled` disarms by nonce (`agents/state.rs:336`) on a confirmed submit and clears the in-flight marker.
  - `should_arm_rename` is at `pty.rs:3176` and used at `pty.rs:1825`; its existing tests (`pty_launch_rename_input_tests.rs:37-40`) stay valid. A new function `should_arm_rename_pending` (stub exists) adds the DB flag.
  - `Database::rename_session` is at `db/sessions.rs:98`, `find_session` at `:47`. `Session` has no field for the flag and gets none (it is built literally in many tests); the flag has its own accessors.
  - Migrations are registered by hand in the array in `Database::migrate` (`db/mod.rs:265-300`); the latest is `034_session_layout.sql` at `:299`. The version test at `db/mod.rs:861-867` asserts 34 and must become 35.
  - Claude Code passes `--name=<name>` on every launch, resume included: `cc_launch_args` (`agents/claude_code/adapter.rs:124-132`), called from `spawn` at `:249`. It has no pending state, so Claude Code sessions never set `codex_rename_pending`.
- Existing test homes: pure CC arg tests in `agents/claude_code/adapter_args_tests.rs` (imports `super::cc_resume_args`; mounted by a `#[path]` mod at `adapter.rs:351`); `pty.rs` has an inline test module with launch-command and quoting tests (find with a grep for `posix_maybe_quote`).

## Execution order (pending-rename revision runs after steps 1 to 8)

R1. Migration `src-tauri/migrations/035_codex_rename_pending.sql`: `ALTER TABLE sessions ADD COLUMN codex_rename_pending INTEGER NOT NULL DEFAULT 0;`. Register it at the end of the `migrate()` array and update the version test to 35.
R2. `Database::set_codex_rename_pending(id, bool)` and `codex_rename_pending(id) -> Result<bool>` in `db/sessions.rs` (stubs exist; the unknown-id read returns `false`).
R3. `rename_session_inner`: for a Codex session, set the flag when it is not live, and when the live delivery is blocked (beside the existing re-arm). Never for other agents.
R4. `deliver_rename` settle: on a confirmed submit, after the nonce-gated disarm, clear the DB flag when no pending entry remains. Needs a `SharedDb` clone in the closure; take the DB lock only inside the callback.
R5. `start_claude_session`: read the flag from the same `find_session` read neighbourhood (use `codex_rename_pending`), call `should_arm_rename_pending` at `pty.rs:1825` instead of `should_arm_rename`.

## Execution order

1. Pure Codex rename module (state, classifiers, `rename_text`) and its Red tests.
2. `clean_session_name` and `cc_name_args` with Red tests.
3. `SpawnContext.session_name` and the 16 construction sites.
4. Whitelist quoter and its Red tests.
5. `launch_renames` in `AgentRuntimeState`, `draft_clean` map in `PtyManager`, `SessionDelivery::draft_clean`, `drain_launch_rename`, with `MockDelivery` tests.
6. Input choke points, `*_inner` seams, arm, teardown, `rename_session` disarm, with harness tests.
7. `Stop` handler wiring in `hooks/server.rs`.
8. Full check and manual walk.

## Plan

### Pure module (`agents/codex/launch_rename.rs`, tests in `launch_rename_tests.rs` via `#[path]`)

- `pub(crate) struct LaunchRename { pty_id: String, turn_completed: bool }` with `arm(pty_id)`, `note_stop(&mut self, live_pty: Option<&str>)`, `eligible(&self, live_pty: Option<&str>) -> bool`.
- `pub(crate) enum InputKind { Submit, Edit, Ignore }`, `classify_key(code, shift, ctrl, alt, meta)`, `classify_bytes(&[u8])`.
- `rename_text(name: Option<&str>) -> Option<String>` returns `/rename <clean name>` (no `\r`: the submit is separate), using `clean_session_name` and `sanitize_for_pty`.
- `clean_session_name(&str) -> Option<String>` in `agents/mod.rs` (shared by CC and Codex).

### CC name args

- `fn cc_name_args(name: Option<&str>) -> Vec<String>` in `claude_code/adapter.rs`: `["--name=<clean>"]` or empty, appended right after `cc_resume_args`. Tests in `adapter_args_tests.rs`.

### `SpawnContext` and quoter

- `session_name: Option<&'a str>`, `None` at all non-PTY sites; at `pty.rs:1731` fill from the same `find_session` read as `launch_options`.
- `posix_maybe_quote` becomes the whitelist `[A-Za-z0-9_./:@%+,=-]` with first char not `=` or `~`, and the empty string quoted as `''`; update its doc comment.

### State and delivery

- `AgentRuntimeState.launch_renames: Arc<DashMap<String, LaunchRename>>` plus methods `arm_launch_rename(sid, pty_id)`, `disarm_launch_rename(sid)`, `note_launch_stop(sid)` (compares with the current `live_pty`; the real stale protection is the kill disarm and the arm-after-spawn order), `launch_rename_eligible(sid)`.
- `PtyManager.draft_clean: DashMap<String, bool>` and `fn note_input(&self, sid, InputKind)` (skips ids containing `::`).
- `SessionDelivery::draft_clean(&self, session_id) -> bool` with default `true`; `AppBridge` reads the `PtyManager` map; `MockDelivery` gets a setter.
- `delivery::drain_launch_rename(db, delivery, agents, session_id) -> usize`: the six steps in design §3. The `on_settled` callback, on `submitted == true`, disarms first and then clears the marker; on `false` it only clears the marker. It takes no lock beyond the existing in-flight set and the DB lock for the name read, never together.

### Input wiring and seams in `pty.rs`

- `note_input` is called from `terminal_input`, `terminal_paste`, `write_session_data`, `paste_to_session`, `submit_to_session`, the alt-screen branch of `terminal_scroll`, and `terminal_mouse_button` (press, with `TerminalSession::is_mouse_grabbed()` true; the accessor exists at `terminal/session.rs:884`, make it `pub`).
- Extract `terminal_paste_inner`, `terminal_scroll_inner`, `terminal_mouse_button_inner`, and a `terminal_input_inner` for the non-aux part, each `(&PtyManager, ...)`. The commands become thin wrappers. If an extraction is more than a mechanical move, test the `note_input` call through the smaller entry point instead.
- `start_claude_session`: after a successful spawn, when Codex and `should_arm_rename(...)`, call `arm_launch_rename(sid, pty_id.clone())`; otherwise disarm any stale entry.
- `kill_session_pty_inner`: disarm and drop the `draft_clean` entry (the agents state is already passed in).
- `rename_session` calls `rename_session_inner(&Database, &AgentRuntimeState, sid, name)`: DB write, then disarm. For a live Codex session it then calls `delivery::deliver_rename` (shared with `drain_launch_rename`) through an `AppBridge`; the command gains `AppHandle`. When `deliver_rename` returns false (a guard failed), it calls `arm_launch_rename(sid, live_pty)` with `turn_completed = true`, replacing any entry. Keep the logic in a function taking `&dyn SessionDelivery` so tests use `MockDelivery`.
- `src/components/layout/Sidebar.tsx`: `renameCommandFor` (`:233-245`) returns `null` for `codex`, so `renameSession` (`:253-260`) stops writing the raw text. Extract `renameCommandFor` to `src/lib` (pure, exported) so a vitest can pin it: codex `null`, claude-code `/rename`, pi `/name`, opencode `null`.

### `Stop` handling in `hooks/server.rs`

- In the existing `Stop` drain block, after `drain_idle` and `drain_worktree_outcomes`: `agent_state.note_launch_stop(csid)`, then `drain_launch_rename(db, &bridge, agent_state, csid)`. The note must happen before the drain so the first `Stop` can make the rename eligible. The block already gates on `top_level` and `stop_drain_allowed`. Do not add the rename to the readiness poll.

## Per-phase risk

- [Whitelist quoter alters existing launch tests] → today's args are all inside the whitelist; run `cargo test` after step 4.
- [`SpawnContext` literal sites missed] → the compiler flags each; grep `SpawnContext {` to confirm 16.
- [Overlap with another wake] → the shared in-flight marker; tests with a held marker.
- [Codex rejects `/rename` while a task runs] → not detectable; accepted limit, walk 7.7 records it.
- [Draft state wrong on a missed input path] → conservative direction: a missed `Edit` is the only unsafe one; the harness tests pin every listed path.
- [Frozen platforms] → no `cfg` needed; all new code is pure or uses existing seams.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- `rustfmt --edition 2024 --config skip_children=true` on each touched file (never bare `cargo fmt`)
- `npx tsc --noEmit` and `pnpm test` (no frontend change expected; run to confirm nothing broke)
- Manual walk: see the Verification group in `tasks.md`.
