## 1. Codex merge hardening and install (Rust)

- [x] 1.1 Test (Red): specs `codex-adapter` scenarios "Setup on fresh Codex install", "Setup with existing user hooks", "Re-running the install changes nothing", "Invalid JSON is never replaced", "Malformed top-level hooks value is normalized" (kept title; the body rejects with an error), "Malformed Nergal event value fails the install", "Unrelated malformed event does not block the install", "Each event runs its pinned command", "Existing Nergal entries keep their position", "The path resolver picks CODEX_HOME" and the transport scenarios (resolved path, six events, no PermissionRequest) (temp directory, no real home), written by a separate test-writer
- [x] 1.2 Add `codex_hooks_path()` and change the `UserPromptSubmit` command to `nergal hook send user-prompt`; make the merge in `src-tauri/src/agents/codex/setup.rs` return `Result`, fail on the malformed cases, and remove `unwrap`/`expect`
- [x] 1.3 Add `run_codex_setup_at(path)`: load, merge, skip when unchanged, back up to `hooks.json.bak`, write with `crate::atomic_write::write_atomic`
- [x] 1.4 Remove the old own `write_atomic` and the async home-bound runner, or keep one thin wrapper with a caller; drop the unused re-export at `adapter.rs:629` if nothing uses it

## 2. nergal hook send in global hooks

- [x] 2.1 Test (Red): specs `codex-adapter` "nergal hook send is quiet outside a Nergal session" scenarios (`send_hook_event_with` with injected env and ancestor lookup, a non-existent temporary socket, the `--agent` tag; `main` only maps the outcome), the pure drop decision (`is_foreign_agent_event` truth table and `should_drop_foreign_event` with an injected session-agent lookup, in `server_foreign_drop_tests.rs`), a clap parse test for `send stop --agent codex`, and "The Stop notification names the agent". The order of the drop before `record_turn_end_owner` and `process_event` in `handle_hook_line` is covered only by walk 5.6
- [x] 2.2 Add `send_hook_event_with` in `hooks/cli.rs` (socket check before the walk, `NERGAL_SESSION_ID` only, `--agent` tag) and map its outcome in `main.rs`
- [x] 2.3 Add `is_foreign_agent_event` and drop foreign events in `handle_hook_line` before `process_event`; add `stopNotificationTitle` in `src/lib/` and use it at `hooks.ts:197`
- [x] 2.4 Add `resolve_codex_hooks_path`, use it in the transport and the install, and drop `PermissionRequest` from the declared events in `agents/codex/adapter.rs`

## 3. Codex probe and commands

- [x] 3.1 Test (Red): specs `codex-adapter` "Codex hooks status probe" scenarios (including the `error` field) and "A successful Codex install refreshes the hook-trust status" through `install_then(path, on_success)` with a counting closure
- [x] 3.2 Add `codex_hooks_status_at(path, codex_installed, binary_on_path)` returning `registered`, `hooks_path`, `binary_on_path`, `codex_installed`, `error`, read-only
- [x] 3.3 Make `setup::binary_on_path` `pub(crate)`
- [x] 3.4 Add `setup_codex_hooks_status` and `setup_codex_hooks` in `commands/workspaces_sessions.rs`; pass `request_refresh` as the `on_success` of `install_then`; register both in `lib.rs`

## 4. Launch dialog covers Codex (frontend)

- [x] 4.1 Test (Red): specs `setup-wizard` scenarios (modified dialog requirements, "Codex target of the launch dialog", "Configure runs the targets in order and reports each") against pure helpers in `src/lib/hooksSetup.ts` (wait for both probes, no runnable target disables Configure, rejected Codex probe shown with its error): open decision, targets, Configure gate, per-target title/path/backup, order, continue-after-failure, no rerun of succeeded targets, Codex probe `error`
- [x] 4.2 Add `CodexHooksStatus` to `src/lib/types.ts` and the helpers to `src/lib/hooksSetup.ts`
- [x] 4.3 Update `HooksSetupDialog.tsx` to probe both agents, use per-target copy, run Claude Code then Codex with per-target results, keep the dialog open with the messages on failure, and show the `/hooks` hint in the toast after Codex setup (English copy)
- [x] 4.4 Test (Red): the notice copy constant in `src/lib/codexHookNoticeCopy.ts` contains `/hooks`, `relaunch Nergal` and `[features]`; then extract the copy there and render it from `CodexHookNotice.tsx`

## 5. Verification

- [x] 5.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- [x] 5.2 `rustfmt --edition 2024 --config skip_children=true` on each changed Rust file (never bare `cargo fmt`)
- [x] 5.3 `npx tsc --noEmit` and `pnpm test`
- [x] 5.4 Audit added comments (WHY only) and grep the diff and change folder for real machine paths
- [x] 5.5 Walk (user, built app): with Codex installed and no Nergal hooks, launch Nergal; the dialog names the Codex hooks file; "Configure" installs them and a `.bak` appears if a file existed (user walk 2026-12-02, row A1)
- [x] 5.6 Walk: open a Codex session; the notice asks to approve the hooks; after `/hooks` approval the notice disappears; a Codex session's stop notification reads "Codex stopped" (user walk 2026-12-02, row A2). Stop and PostToolUse events carry the session id even if Codex sanitizes the hook environment (test: `src-tauri/src/hooks/cli_send_tests.rs::the_session_id_is_recovered_from_an_ancestor_by_the_nergal_key_only`). A `codex exec` event inside a Claude Code session is dropped by the agent tag (test: `src-tauri/src/hooks/server_foreign_drop_tests.rs::a_codex_tagged_event_in_a_claude_session_is_dropped`). The notification title names the agent (test: `src/lib/stopNotification.test.ts`)
- [x] 5.7 Walk: relaunch Nergal; the dialog does not open and the file is unchanged; a user's own hook entry in the same file is still there (user walk 2026-12-02, row A3)
