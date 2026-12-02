# Implementation Plan: codex-plan-tasks

> Grounded in the fri-651 worktree, symbols verified 2026-12-02.

## Verified codebase facts (do not re-assume)

- `process_task_event(app, tool_name, tool_input, session_id, db)` is at `src-tauri/src/hooks/server.rs:2187`. The TodoWrite branch is `:2198-2289`: build tasks, tombstone visible tasks missing from the incoming ids (`:2254-2260`), skip tombstoned ids on upsert (`:2262-2266`), emit `tasks:update` with `{session_id, tasks}` (`:2276-2287`), then `return`.
- It is called from the PostToolUse arm at `src-tauri/src/hooks/server.rs:1668-1688` with `csid = nergal_session_id.unwrap_or(session_id)`. There is no agent check there.
- `process_event` drops events with no Nergal session id at `src-tauri/src/hooks/server.rs:1391-1397`.
- `HookEvent::PostToolUse` has `tool_name`, `tool_input: serde_json::Value` (default null), `tool_result`, optional `agent_id` at `src-tauri/src/hooks/events.rs:79-90`.
- `SharedDb = Arc<Mutex<Database>>` at `src-tauri/src/db/mod.rs:103`. `find_session(&self, id) -> Result<Option<Session>>` is at `src-tauri/src/db/sessions.rs:47`; the row has `agent_id` (compared as `row.agent_id != AgentId::codex().as_str()` at `src-tauri/src/hooks/server.rs:1341`).
- `AgentId::codex()` is at `src-tauri/src/agents/mod.rs:74`.
- `tasks.id` is the only primary key (`src-tauri/migrations/001_initial.sql:21-22`; same in `031_session_child_fk_cascade.sql:21-22`). `upsert_task` does `ON CONFLICT(id) DO UPDATE` (`src-tauri/src/db/tasks_costs.rs:16`) and does not touch `created_at`.
- `get_visible_tasks` orders by `created_at` (`src-tauri/src/db/tasks_costs.rs:52-54`). `get_tombstoned_task_ids` returns every `deleted` row (`:82-91`). `mark_all_tasks_deleted` and `mark_completed_tasks_deleted` tombstone (`:44`, `:24`).
- `Task` and `TaskStatus` are in `src-tauri/src/tasks/mod.rs:5-22`. `tasks/mod.rs` has no test module yet.
- Frontend: `tasks:update` listener at `src/stores/hooks.ts:290-296` sets `taskMapAtom[sid]`. No change needed.
- `sha2 = "0.10"` is a dependency at `src-tauri/Cargo.toml:43`.
- Codex hooks register for every tool with matcher `*` (`src-tauri/src/agents/codex/setup.rs`, `nergal_event_commands`).
- Codex argv: `codex_args(resume_from, preset, version)` at `src-tauri/src/agents/codex/adapter.rs:265` (now `pub(super)`); `--no-daemon` first, then `resume`/`--last`/`<id>`, then preset flags. `spawn` calls it at `adapter.rs:397`. Its existing tests assert exact argv (`adapter.rs` tests from `:735`), so the flag is added by a wrapper, not inside `codex_args`.
- CODEX_HOME resolution: `resolve_codex_hooks_path(codex_home, home)` at `src-tauri/src/agents/codex/setup.rs:48-56` (empty `CODEX_HOME` falls back to `~/.codex`); `codex_hooks_path()` at `:58`. The config path uses the same rule with `config.toml`.
- `toml = "0.8"` is a dependency (`src-tauri/Cargo.toml:92`).
- Since Codex 0.152 `update_plan` is opt-in (`tools.update_plan.enabled`, default false); `codex` and `codex resume` accept `-c key=value`.

## Execution order

1. Create `src-tauri/src/agents/codex/plan_tasks.rs` with the pure mapping and its tests; declare it in `src-tauri/src/agents/codex/mod.rs`.
2. Add the DB method that removes dropped plan steps in `src-tauri/src/db/tasks_costs.rs`, with a test using the existing in-memory database helper.
3. Add the Codex branch to `process_task_event`.
4. Launch flag: new `src-tauri/src/agents/codex/update_plan_flag.rs` (declared in `mod.rs`) with `update_plan_args(config_text: Option<&str>) -> Vec<String>`, `resolve_codex_config_path(codex_home, home)` and `codex_launch_args(resume_from, preset, version, config_text)`; then wire `spawn` to read the config file and call `codex_launch_args`.
5. Run the project checks.

## Plan

**plan_tasks.rs**
- `plan_tasks_from_input(session_id: &str, tool_input: &Value) -> Option<Vec<Task>>`.
- Trim step text before hashing and counting occurrences. Return `None` when `plan` is non-empty but yields zero valid steps.
- Resolve the arguments object: use `tool_input` if it has a `plan` array; else parse `tool_input` when it is a string; else parse `tool_input.arguments` when it is a string. Return `None` when no `plan` array results.
- For each item: skip items without a string `step`; map status with fallback `pending`; id by decision 2 (sha256 of the trimmed step text, first 8 hex chars, occurrence index counted per text). Empty `description`, `active_form` `None`, empty `blocked_by`.
- An empty `plan` array returns `Some(vec![])` (the agent cleared its plan).

**tasks_costs.rs**
- `delete_task_rows(&self, session_id, ids: &[String])`: hard delete the given ids of the session, whatever their status. The caller decides which ids: visible rows missing from the plan, and `codex-plan:` tombstones missing from the plan.

**server.rs**
- In `process_task_event`, before the TodoWrite branch: when `tool_name == "update_plan"`, look up the session under the db lock; continue only for `AgentId::codex()`. Call `plan_tasks_from_input`; on `None` return silently after a `tracing::debug!`.
- Gate helper: `fn codex_plan_applies(session_agent_id: &str, payload_agent_id: Option<&str>, tool_name: &str) -> bool` in `src-tauri/src/agents/codex/plan_tasks.rs`; tested in `plan_tasks_tests.rs`. It is true only for agent `codex`, tool `update_plan` and no payload `agent_id`.
- Gate: session agent is Codex, and the payload `agent_id` is `None` (sub-agent events are ignored with a `tracing::debug!`; see the `agent_id` convention near `server.rs:1447`). `process_task_event` needs the payload `agent_id`, so pass it from the PostToolUse arm at `:1668-1688`.
- The parser logs a debug line with a truncated `tool_input` when it returns `None`.
- Both hard deletes touch only ids with the `codex-plan:` prefix.
- Tests live in `src-tauri/src/agents/codex/plan_tasks_tests.rs`, declared in `plan_tasks.rs` with `#[cfg(test)] #[path = "plan_tasks_tests.rs"] mod tests;`.
- `apply_codex_plan(db: &Database, session_id, Vec<Task>) -> Vec<Task>`: delete visible rows and `codex-plan:` tombstones whose id is not in the plan; upsert tasks whose id is not tombstoned; return the visible list in plan order. Tested with `Database::open_in_memory` (`src-tauri/src/db/mod.rs:204`).
- The branch emits `tasks:update` with the returned list.
- Extract the shared "emit tasks:update" struct only if it removes duplication without touching the TodoWrite behavior; otherwise reuse the same local struct shape.

**update_plan_flag.rs** (a signature-only stub exists, with tests in `update_plan_flag_tests.rs` via `#[path]`)
- `update_plan_args(None)` and any text where the key is not boolean `false` return `["-c", "tools.update_plan.enabled=true"]`; boolean `false` (table, dotted keys, or inline table) returns an empty vec. Parse with `toml::Table`; a parse error returns the flag. Read only `tools.update_plan.enabled`.
- `resolve_codex_config_path(codex_home, home)`: `CODEX_HOME/config.toml` when non-empty, else `<home>/.codex/config.toml`, else `None`.
- `codex_launch_args(...)`: `update_plan_args(config_text)` placed before the `resume` subcommand, followed by `codex_args(...)` unchanged (the flag pair may sit before or after `--no-daemon`, both are global options).
- `spawn` (`adapter.rs:397`): read the file at the resolved path with `std::fs::read_to_string(..).ok()`, no logging of its content, and call `codex_launch_args`. Missing or unreadable file gives `None`.

## Per-phase risk

- Hook payload shape differs → tolerant parser, covered by unit tests for object and string forms; walk check W1.
- Lock held across `find_session` and the writes → take the db lock once, as the TodoWrite branch does.
- Changing the TodoWrite block by accident → do not edit it; add the new branch beside it. Existing behavior stays covered by the manual Claude check.
- Hard delete of a tombstone whose step is still in the plan → the caller only passes ids missing from the plan; test covers it.
- Unknown `-c` key on a future Codex → walk W1 launches a session; the pair is a single constant in one place.
- Config opt-out misread (e.g. string `"false"`) → only boolean `false` disables; covered by tests.
- Sub-agent events overwrite the main plan → ignore events with a payload `agent_id`; if Codex leaves it unset, accepted risk observed in walk W4.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test`.
- `rustfmt --edition 2024 --config skip_children=true` on each touched file.
- `npx tsc --noEmit` and `pnpm test` (no frontend change; confirms nothing broke).
- Walk checks listed in tasks.md.
