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

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- [x] 4.2 `rustfmt --edition 2024 --config skip_children=true` on each touched Rust file
- [x] 4.3 `npx tsc --noEmit` and `pnpm test`
- [x] 4.4 Audit added comments: WHY only; no `unwrap()` or `expect()` outside tests; no machine paths in repo files
- [ ] 4.5 Walk W1 (built app, Codex session): first confirm Codex actually calls `update_plan`: ask it for a multi-step plan using its plan tool. If it never calls it, record that the tool is off and that enabling it is the user's Codex setting (Nergal does not edit Codex config); stop there. Otherwise its steps appear in the Tasks panel in plan order. If nothing appears, rerun Nergal with `RUST_LOG=debug` and check the PostToolUse `tool_name=update_plan` line, the parser debug line and the sub-agent gate debug line; record the `tool_input` shape and whether the main-thread payload carries `agent_id`. Precondition: FRI-652 installed and the Codex hooks trusted. A rollout fallback (design decision 6) follows only if other hooks fire but `update_plan` does not reach PostToolUse
- [ ] 4.6 Walk W2 (Codex session): as Codex works, step statuses advance from pending to in_progress to completed in the panel without duplicate rows
- [ ] 4.7 Walk W3 (Claude Code session): TodoWrite and TaskCreate tasks still appear and update as before
- [ ] 4.8 Walk W4 (Codex session with a sub-agent): a sub-agent plan call does not overwrite the main plan; note whether the payload `agent_id` is set for sub-agents (debug log)
- [ ] 4.9 Walk W5 (Codex session in Plan mode): ask for a plan in Plan mode; no spurious tasks appear from a rejected `update_plan`
