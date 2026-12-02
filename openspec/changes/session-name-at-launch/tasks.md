## 0. Spike (user, before build)

- [x] 0.1 Spike (user, before build), done 2026-12-02 (result in `design.md`, "Spike result"): in an idle Codex 0.173 session in Nergal, copy `/rename prueba`, paste it with the terminal paste, and press Enter. The title changes and the composer empties. This blocks groups 1, 4, 5 and 6 (the Codex groups). Groups 2 and 3 (Claude Code and quoting) do not depend on it. If it fails, stop and return the Codex path to the user.

## 1. Codex rename state (pure)

- [x] 1.1 Test (Red): in `agents/codex/launch_rename_tests.rs`, cover these scenarios. `eligible` is false before any `note_stop`. After `note_stop(Some(own pty))` it is true for `Some(own pty)` and false for `Some(other pty)` and `None`. `note_stop(Some(other pty))` never makes it eligible (late `Stop` of an earlier launch). `classify_key("Enter", no mods)` and `"NumpadEnter"` give `Submit`; `classify_key("Enter", shift)` gives `Edit`; `"ShiftLeft"`, `"ControlRight"`, `"AltLeft"`, `"MetaLeft"`, `"CapsLock"` give `Ignore`; `"KeyA"` gives `Edit`. `classify_bytes(b"")` gives `Ignore`, `b"x\r"` gives `Submit`, `b"x"` gives `Edit`, `b"\x1b[200~x\x1b[201~"` gives `Edit`.
- [x] 1.2 Add `agents/codex/launch_rename.rs` with `LaunchRename`, `InputKind`, `classify_key`, `classify_bytes`. Declare it in `agents/codex/mod.rs` and mount the test file with `#[path]`.
- [x] 1.3 Test (Red): `clean_session_name` strips `\r`, `\n`, `\t`, ESC, trims, returns `None` for `""` and whitespace-only input, keeps inner spaces and non-ASCII (`"  fix login ñ "` gives `Some("fix login ñ")`). `rename_text(Some("  fix login\r\n"))` gives `Some("/rename fix login")`; `None`, `Some("")` and `Some(" \r ")` give `None`; a name with an embedded ESC sequence is sanitized.
- [x] 1.4 Add `clean_session_name` to `agents/mod.rs` and `rename_text` next to the state.

## 2. Claude Code name args

- [x] 2.1 Test (Red): in `agents/claude_code/adapter_args_tests.rs`, `cc_name_args(None)` is empty; `Some("fix login")` gives `["--name=fix login"]`; `Some("  a\r\nb\tc  ")` gives `["--name=abc"]`; `Some("")` and `Some("  \r\n ")` are empty; `Some("-x")` gives `["--name=-x"]`.
- [x] 2.2 Test (Red): in `adapter.rs` tests, `spawn` with `session_name: Some("fix login")` gives args `["--name=fix login"]` fresh and `["--resume", "aaaa-1111", "--name=fix login"]` on resume; `session_name: None` keeps fresh `args` empty. `resume_from == Some("resume_pick")` with `Some("x")` gives `["--resume", "--name=x"]`. Follow the `if let Ok(spec) = a.spawn(...)` guard of neighbouring tests.
- [x] 2.3 Add `session_name: Option<&'a str>` to `SpawnContext` (`agents/mod.rs`) and set it at all 16 literal sites (`None` except the PTY layer). Add `cc_name_args` and append it after `cc_resume_args` in `spawn`.

## 3. Launch-command quoting (whitelist)

- [x] 3.1 Test (Red): in the `pty.rs` test module, `posix_maybe_quote` leaves `--resume`, `aaaa-1111`, `--permission-mode`, `workspace-write`, `--name=abc`, `/usr/bin/claude` and `a.b_c:d@e%f+g,h=i-j` unquoted. It single-quotes `fix*bug`, `a?b`, `a[1]`, `~x`, `#1`, `a{b,c}`, `hi!`, `fix^bug`, `=foo`, `a b`, `a\nb` and the empty string. `build_launch_command` for `ShellKind::Posix` with args `["--name=fix*bug #1 ~x {a,b} !! $(id) 'q'"]` renders one single-quoted word with `'\''` for each `'`.
- [x] 3.2 Invert `posix_maybe_quote` to the whitelist `[A-Za-z0-9_./:@%+,=-]` with first char not `=` or `~`; fix its doc comment. Run the existing launch-command tests and fix only expectations that held characters outside the whitelist.

## 4. Delivery path: `drain_launch_rename`

- [x] 4.1 Test (Red), with `MockDelivery` and a plain `AgentRuntimeState` (no `tauri::test`), in `mcp/delivery.rs` tests: with an armed, completed, eligible entry, a DB session named `fix login`, ready and clean draft, `drain_launch_rename` returns 1, `wake_calls() == 1`, and the pasted note equals `/rename fix login` (extend `MockDelivery` to record the last note). Settling `true` clears the in-flight marker and disarms. Settling `false` clears the marker and leaves the entry armed, so a second drain pastes again. Each of these returns 0 with zero pastes and leaves the entry armed: no `note_stop` yet (before the first `Stop`); stale `pty_id`; `ready == false`; `draft_clean == false`; the in-flight marker already held (simulating a worktree-outcome or cross-session wake). A session with no entry returns 0 and never calls `ready_for_wake`. An empty name disarms, clears the marker, returns 0. A paste error clears the marker and leaves the entry armed. A second drain while the first is un-settled returns 0 (at most once).
- [x] 4.2 Add `launch_renames` to `AgentRuntimeState` with `arm_launch_rename`, `disarm_launch_rename`, `note_launch_stop`, `launch_rename_eligible`; add the defaulted `SessionDelivery::draft_clean` with the `AppBridge` override and the `MockDelivery` setter; add `drain_launch_rename` in `mcp/delivery.rs`.

## 5. Input wiring, arm, disarm, teardown

- [x] 5.1 Test (Red), pure: `should_arm_rename(is_codex, resume_requested: Option<&str>, resume_resolved: Option<&str>)` is true only for `(true, None, None)`; false for Codex with a resume request that resolved to `None`, and false for non-Codex.
- [x] 5.2 Test (Red), with the captured-writer harness (`pty_deliver_prompt_tests.rs`) and no `tauri::test`: after a dirty input, `deliver_prompt` leaves `draft_clean` true; `paste_to_session(.., false)` leaves it false; `write_session_data("x")` false and `write_session_data("x\r")` true; `submit_to_session` true; `terminal_paste_inner` false; `terminal_scroll_inner` on the alt screen false and off the alt screen unchanged; `terminal_mouse_button_inner` press with reporting on (turn it on with `advance_bytes(b"\x1b[?1000h")` on the session) false, press with reporting off unchanged, move unchanged; the `terminal_input_inner` path gives true for a bare Enter, false for `KeyA` and Shift+Enter, unchanged for `ShiftLeft`. `note_input` on `"s1::shell"` and on an unknown id does nothing.
- [x] 5.3 Test (Red): relaunch and teardown. `kill_session_pty_inner` disarms the entry and drops the `draft_clean` flag. Arming again with a new `pty_id` replaces the entry. `rename_session_inner` writes the new name to the DB and disarms the entry.
- [x] 5.3b Test (Red), with `MockDelivery` and a plain `AgentRuntimeState`: `deliver_rename` for a ready, clean, unmarked Codex session pastes `/rename new name` (one `wake_calls()`) and no raw `\r` write; with `draft_clean == false`, `ready == false` or the marker held it pastes nothing; `rename_session_inner` for a Codex session changes the stored name in every case, and when a guard fails it leaves one armed, completed entry (replacing a launch entry) so the next `note_launch_stop` plus `drain_launch_rename` pastes `/rename <new name>`. Vitest: `renameCommandFor` returns `null` for `codex` and `opencode`, `/rename` for `claude-code`, `/name` for `pi`.
- [x] 5.4 Add `draft_clean` and `note_input` to `PtyManager`. Extract the `*_inner` seams and call `note_input` from every path listed in `implementation.md`. Arm in `start_claude_session` with `should_arm_rename` and the spawn's `pty_id`. Disarm in `kill_session_pty_inner`. Add `rename_session_inner` and change `rename_session` to call it with `State<AgentRuntimeState>`.
- [x] 5.5 In `start_claude_session`, read `name` and `launch_options` from one `find_session` read and pass `session_name` into `SpawnContext`.

## 6. Stop handler

- [x] 6.1 In the `Stop` drain block of `process_event` (`hooks/server.rs`), call `note_launch_stop(csid)` and then `drain_launch_rename` after `drain_idle` and `drain_worktree_outcomes`. This is thin wiring over the tested functions; the ordering rule (note before drain, drains before rename) is checked in review and the walk.

## 7. Pending rename for non-live Codex sessions (walk fix)

- [ ] 7.1 Test (Red): migration column and accessors (`db/codex_rename_pending_tests.rs`), arm decision (`pty_launch_rename_pending_tests.rs`), settle clearing (`mcp/delivery_rename_pending_tests.rs`), manual rename marking (`commands/workspaces_sessions_rename_pending_tests.rs`); written by a separate test-writer, files locked in `handoff/.red-tests`
- [ ] 7.2 Add `src-tauri/migrations/035_codex_rename_pending.sql` (`sessions.codex_rename_pending INTEGER NOT NULL DEFAULT 0`, no FK), register it in the `migrate()` array and bump the version test in `db/mod.rs` to 35
- [ ] 7.3 Implement `Database::set_codex_rename_pending` and `codex_rename_pending` (replace the stubs)
- [ ] 7.4 In `rename_session_inner`, mark the flag for a Codex session that is not live, and for a live one whose delivery is blocked
- [ ] 7.5 In `deliver_rename`, clear the flag on a confirmed submit when no newer pending entry remains; keep it on failure, blocked drain and teardown
- [ ] 7.6 Implement `should_arm_rename_pending` (replace the stub) and call it from `start_claude_session`, reading the flag; a resume without the flag stays unarmed
- [ ] 7.7 Walk (built app, Codex): rename a Codex session that is not live, open it (resume), finish one turn; the Codex thread title becomes the new name and the sidebar shows no change. Close and reopen it; no second rename is sent. Restart Nergal between the rename and the resume; the rename still arrives. Rename a live Codex session with half-typed text; it lands after Enter and the next turn ends

## 8. Verification

- [ ] 8.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- [ ] 8.2 `rustfmt --edition 2024 --config skip_children=true` on every touched `.rs` file (never bare `cargo fmt`).
- [ ] 8.3 `npx tsc --noEmit` and `pnpm test`.
- [ ] 8.4 Audit added comments (WHY only), no `unwrap()`/`expect()` outside tests, no real machine paths in repo files.
- [ ] 8.5 Walk, Claude Code (built app): create a session named `fix login`; the Claude Code title shows `fix login` without a manual `/rename`. Stop it, rename it in the sidebar, resume it; the title shows the new name. Create a session named `-x*bug #1 =y`; it launches without a shell error and shows that name. Start a Claude Code session with the resume picker (`resume_pick`) and a name; the picker still opens and the name applies.
- [ ] 8.6 Walk, Codex (built app, hooks trusted): create a fresh Codex session, send one prompt, wait for the answer; the session title becomes the sidebar name. Repeat with half-typed text in the input box when the answer finishes; the text stays intact and the rename lands after you press Enter and the next turn ends. Resume a Codex session; no rename is sent.
- [ ] 8.7 Walk, Codex queued follow-up: queue a follow-up (Tab) during the first turn; the rename must not corrupt the follow-up. Record whether Codex accepted the rename or rejected it as busy (accepted limit). Also press Esc during a first turn; report whether the rename lands and the input box stays clean.
- [ ] 8.8 Walk, Codex popup limit: type `@src/ma` during a turn and accept the file popup with Enter; report whether the rename lands on that text (accepted limit, record the result).
- [ ] 8.9 Walk, untrusted hooks: with Codex hooks untrusted, finish a turn; no rename happens and the manual sidebar rename still works.
- [ ] 8.10 Walk, Codex manual rename: rename a live idle Codex session in the sidebar; the Codex thread title changes and the composer is empty. Rename a live Claude Code session; it still works as before.
- [ ] 8.11 Walk, Codex approval limit: type `abc` in the composer during a turn, approve a Codex approval overlay with Enter, then let the turn end; report what is sent (accepted limit).
