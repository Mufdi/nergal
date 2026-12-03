## 1. Plan mapping (pure function)

- [x] 1.1 Test (Red): scenarios "Plan replaces the task list", "A status change keeps the task identity", "A reworded step becomes a new task", "Identical step text gets distinct ids", "Task ids do not collide across sessions", "Plan arguments given as a JSON string", "Unusable plan input changes nothing", "Unknown status falls back to pending", "Whitespace around step text does not split identity", "A plan with no valid step changes nothing", "An empty plan clears the list", "Plan arguments nested in an arguments string" as unit tests of `plan_tasks_from_input` in `src-tauri/src/agents/codex/plan_tasks_tests.rs` (declared from `plan_tasks.rs` with `#[path]`) (written by a separate test-writer)
- [x] 1.2 Create `plan_tasks.rs` with `plan_tasks_from_input`: tolerant argument lookup, status mapping, id `codex-plan:<session_id>:<8 hex of sha256(step)>:<n>`; declare the module in `src-tauri/src/agents/codex/mod.rs`

## 2. Database support

- [x] 2.1 Test (Red): "A dropped step is removed", "A step deleted by the user stays hidden", "A deleted step that the plan drops can return" and "Other tasks of the session are untouched" (both hard deletes limited to the `codex-plan:` prefix) against `apply_codex_plan` on `Database::open_in_memory`, seeding a workspace and a session row first (foreign keys are on). Cover the DB-effect clauses: a dropped step's row is gone from `get_visible_tasks`, a user-deleted step that stays in the plan stays hidden, and a dropped `codex-plan:` tombstone can return
- [x] 2.2 Add `delete_task_rows(session_id, ids)` to `src-tauri/src/db/tasks_costs.rs`; it hard deletes the given ids; add `apply_codex_plan(db, session_id, tasks)` beside it or in `plan_tasks.rs`

## 3. Hook wiring

- [x] 3.1 Test (Red): "Claude Code sessions are not affected", "A sub-agent event is ignored" as tests of a pure gate helper taking the session agent id, the payload `agent_id` and the tool name
- [x] 3.2 Add the `update_plan` branch to `process_task_event` in `src-tauri/src/hooks/server.rs`: gate by session agent and payload `agent_id` (pass it from the PostToolUse arm; log ignored sub-agent events), map, remove dropped rows, upsert non-tombstoned tasks, emit `tasks:update` in plan order
- [x] 3.3 Confirm by diff that the TodoWrite, TaskCreate and TaskUpdate branches are unchanged

## 4. Launch flag (FRI-651 walk fix)

- [x] 4.1 Test (Red): scenarios "A fresh launch enables update_plan", "A resume enables update_plan", "An explicit opt-out is respected", "A missing or malformed config enables update_plan" as unit tests of `update_plan_args`, `resolve_codex_config_path` and `codex_launch_args` in `src-tauri/src/agents/codex/update_plan_flag_tests.rs` (written by a separate test-writer; the file is locked)
- [x] 4.2 Implement `update_plan_args` (TOML parse, only boolean `false` at `tools.update_plan.enabled` opts out) and `resolve_codex_config_path` in `src-tauri/src/agents/codex/update_plan_flag.rs`
- [x] 4.3 Implement `codex_launch_args` (flag before the subcommand, `codex_args` unchanged) and wire `CodexAdapter::spawn` to read `$CODEX_HOME/config.toml` or `~/.codex/config.toml` and use it; no logging of the file content

## 5. Verification

- [x] 5.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- [x] 5.2 `rustfmt --edition 2024 --config skip_children=true` on each touched Rust file
- [x] 5.3 `npx tsc --noEmit` and `pnpm test`
- [x] 5.4 Audit added comments: WHY only; no `unwrap()` or `expect()` outside tests; no machine paths in repo files
- [x] 5.5 Walk W1 (built app, Codex session, no manual Codex config): start a Codex session; its argv carries `-c tools.update_plan.enabled=true`. Ask for a multi-step plan using its plan tool; its steps appear in the Tasks panel in plan order. Repeat after resuming the session. If nothing appears, rerun Nergal with `RUST_LOG=debug` and check the PostToolUse `tool_name=update_plan` line, the parser debug line and the sub-agent gate debug line; record the `tool_input` shape and whether the main-thread payload carries `agent_id`. Precondition: FRI-652 installed and the Codex hooks trusted. Also check once that a config with `[tools.update_plan]` `enabled = false` launches with no `-c` pair. A rollout fallback (design decision 6) follows only if other hooks fire but `update_plan` does not reach PostToolUse (user walk 2026-12-02, row R3; test: `src-tauri/src/agents/codex/update_plan_flag_tests.rs::a_resume_by_id_carries_the_flag_before_the_subcommand` and `a_table_that_disables_the_tool_passes_no_flag`)
- [x] 5.6 Walk W2 (Codex session): as Codex works, step statuses advance from pending to in_progress to completed in the panel without duplicate rows (user walk 2026-12-02, row R3)
- [x] 5.7 Walk W3 (Claude Code session): TodoWrite and TaskCreate tasks still appear and update as before (user walk 2026-12-02, row H2)
- [x] 5.8 Walk W4 (Codex session with a sub-agent): a sub-agent plan call does not overwrite the main plan (test: `src-tauri/src/agents/codex/plan_tasks_tests.rs::a_sub_agent_event_is_ignored`)
