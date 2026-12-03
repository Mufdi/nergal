Linear: FRI-651
Depends on: FRI-652

## Why

Codex plans multi-step work with its `update_plan` tool. Nergal shows none of it, so the Tasks panel stays empty for Codex sessions. Claude Code sessions already fill that panel.

## What Changes

- Nergal reads each `update_plan` call that Codex reports through its PostToolUse hook.
- Each call replaces the session's task list with the plan steps, in plan order.
- A pure Rust function maps the plan JSON to tasks with stable ids.
- The mapping only runs for sessions whose agent is Codex.
- Claude Code task handling stays as it is.
- No frontend change: the existing `tasks:update` event feeds the Tasks panel.
- Codex `rust-v0.173.0` defaults `tools.update_plan.enabled` to false (`resolve_update_plan_enabled` in `codex-rs/core/src/config/mod.rs`) and `codex -c ... resume` accepts the root-level `-c`. Nergal launches every Codex session with `-c tools.update_plan.enabled=true`, unless the user's Codex config explicitly sets `tools.update_plan.enabled = false`. It never edits the user's config file.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: adds a requirement that Codex `update_plan` calls fill the session's task list.

## Impact

- `src-tauri/src/hooks/server.rs`: `process_task_event` gets a Codex branch.
- `src-tauri/src/agents/codex/`: new pure module for the plan-to-tasks mapping, with unit tests.
- `src-tauri/src/db/tasks_costs.rs`: one new method to remove dropped plan steps.
- `src-tauri/src/agents/codex/update_plan_flag.rs`: pure helpers for the launch flag and the config path; `adapter.rs` `spawn` prepends the flag.
- No schema migration, no new dependency, no frontend change.
