## Red (tasks 1.1, 2.1)

Tests (all Rust, new files wired by `#[cfg(test)] #[path]` lines appended to the parent files):

- `src-tauri/src/agents/claude_code/launch_env_tests.rs` (child of `claude_code/adapter.rs`, uses `super::*`):
  `default_config_keeps_the_session_in_its_tab`, `turning_the_setting_off_restores_claude_codes_behavior`, `the_setting_changes_no_entry_other_than_the_disable_key`.
  Targets `pub(crate) fn cc_launch_env(session_id: &str, keep_in_terminal: bool) -> HashMap<String, String>` in `claude_code/adapter.rs`.
- `src-tauri/src/config_keep_sessions_tests.rs` (child of `config.rs`): `keep_sessions_in_terminal_defaults_true_when_absent_and_round_trips_false`.
  Targets `Config.claude_keep_sessions_in_terminal: bool` (serde default true).
- `src-tauri/src/pty_agent_env_tests.rs` (child of `pty.rs`): `the_agent_shell_receives_the_launch_env`, `auxiliary_shells_get_no_agent_env`.
  Targets `fn apply_agent_env(cmd: &mut CommandBuilder, agent_env: &HashMap<String, String>, agent_session: bool)` in `pty.rs`, next to `apply_pty_env`. Must apply every entry only when `agent_session` is true.
- `src-tauri/src/agents/launch_env_agree_tests.rs` (child of `agents/mod.rs`): `codex_spawn_and_launch_env_agree`, `opencode_spawn_and_launch_env_agree`, `pi_spawn_and_launch_env_agree`, `the_default_launch_env_carries_only_the_session_id`.
  Target the trait method `AgentAdapter::launch_env(&self, session_id: &str) -> HashMap<String, String>` (default: only `NERGAL_SESSION_ID`). The three agree tests call `spawn()`, which needs the agent binary on PATH, so they return early when it is absent (same guard as the existing `spawn_*` adapter tests); the last test needs no binary and fails on any machine.

Command: `cd src-tauri && CARGO_TARGET_DIR=<shared target dir> cargo test --no-run`

Output tail (10 compile errors, all missing API):

    error[E0432]: unresolved import `super::apply_agent_env`   (pty_agent_env_tests.rs:1)
    error[E0425]: cannot find function `cc_launch_env` in this scope   (x4, launch_env_tests.rs)
    error[E0599]: no method named `launch_env` found for reference `&dyn agents::AgentAdapter`
    error[E0599]: no method named `launch_env` found for struct `pi::adapter::PiAdapter`
    error[E0609]: no field `claude_keep_sessions_in_terminal` on type `config::Config`   (x2)
    error[E0560]: struct `config::Config` has no field named `claude_keep_sessions_in_terminal`
    error: could not compile `nergal` (lib test) due to 10 previous errors; 1 warning emitted

## Green (tasks 1.2-3.1)

Commands (shared CARGO_TARGET_DIR):

- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: 0 errors (1 pre-existing warning: unused dependency `pulldown-cmark`).
- `cd src-tauri && cargo test`: `cargo test: 1984 passed, 5 ignored (5 suites)`; the four locked Red files pass unmodified.
- `npx tsc --noEmit`: no output (clean).
- `pnpm test`: `Test Files 81 passed (81)`, `Tests 897 passed (897)`.
- `rustfmt --edition 2024 --config skip_children=true` on each changed Rust file: no diff left.
- `git hash-object` of the four files in `handoff/.red-tests` matches the recorded hashes.
- `openspec validate keep-claude-sessions-in-terminal`: valid (one pre-existing length warning on the cc-adapter requirement).

Deviations: none. Adapters whose `spawn()` no longer builds a map had their now-unused `HashMap` imports removed. The wiring of `start_claude_session` is covered only by the walk (4.2/4.3), as planned.

## Review fixes

- `cargo clippy --all-targets -- -D warnings`: 0 errors (1 pre-existing warning: unused dependency `pulldown-cmark`).
- `cargo test`: `cargo test: 1986 passed, 5 ignored (5 suites)` (1984 + 2 new read-only loader tests); locked Red files unmodified, hashes match.
- `openspec validate keep-claude-sessions-in-terminal`: valid (pre-existing length warning on the ADDED requirement).
- rustfmt `--edition 2024 --config skip_children=true` on the changed Rust files: no diff left.
