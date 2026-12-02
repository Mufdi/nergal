## Context

Claude Code tasks reach the Tasks panel through `process_task_event` in `src-tauri/src/hooks/server.rs`. The TodoWrite branch replaces the session list, writes to SQLite and emits `tasks:update`. The frontend listener fills `taskMapAtom`, and `TasksIsland` renders it.

Nergal does not install its Codex hooks today. Change FRI-652 (`codex-hooks-install`) adds a user action in Nergal that runs `run_codex_setup`; this change depends on it. Once installed and trusted, the hooks register PreToolUse and PostToolUse with matcher `*`, so a PostToolUse for `update_plan` reaches `process_task_event`. Nothing handles it there today. The `update_plan` arguments are `{explanation?, plan:[{step, status}]}` with status `pending|in_progress|completed` (public Codex source, `codex-rs/protocol/src/plan_tool.rs`). Steps have no ids, and each call replaces the whole plan.

The `tasks` table has `id` as the sole primary key, across all sessions. Task rows with status `deleted` are tombstones, and `get_tombstoned_task_ids` cannot tell a user delete from a sync drop.

```mermaid
flowchart LR
    A[Codex update_plan] --> B[PostToolUse hook]
    B --> C[process_task_event]
    C --> D{Session agent is codex?}
    D -- no --> E[ignore]
    D -- yes --> F[plan_tasks_from_input]
    F --> G[remove dropped steps, upsert rest]
    G --> H[tasks:update]
    H --> I[taskMapAtom and TasksIsland]
```

## Goals / Non-Goals

**Goals:**
- Show the live Codex plan in the existing Tasks panel.
- Keep Claude Code task behavior unchanged.
- Keep the mapping in a pure, unit-tested function.

**Non-Goals:**
- No new UI, no new event, no schema change.
- No rollout-tail parsing of `function_call` records.
- No display of `explanation`.

## Decisions

### 1. Consume PostToolUse, match on `tool_name == "update_plan"`

PostToolUse fires after the plan applied. Codex rejects `update_plan` in plan mode, so a PostToolUse never shows a rejected plan.

Alternatives:
- PreToolUse: shows a plan Codex may still refuse. Rejected.
- Rollout tail `function_call` record: needs a new event variant and replay handling on attach. Kept only as the fallback in decision 6.

Payload shape: Codex hooks send `tool_name` and `tool_input`. The input is expected to be the raw arguments object. This is not verified against a live session. The parser therefore accepts `tool_input.plan` as an array, or `tool_input` as a JSON string, or `tool_input.arguments` as a JSON string. The unknowns become walk checks.

Precondition outside Nergal: third-party guides report that recent Codex versions ship `update_plan` disabled (`tools.update_plan.enabled = false`). This is unverified against the official docs. If the tool is off, Codex never calls it and no hook fires. Enabling it is the user's Codex setting; Nergal does not edit Codex configuration. Walk W1 confirms first that Codex calls `update_plan`.

### 2. Step ids: session id plus a hash of the step text plus an occurrence index

Id format: `codex-plan:<session_id>:<first 8 hex of sha256(step text)>:<n>`, where `n` counts earlier steps with identical text in the same plan, starting at 0. `sha2` is already a dependency.

- A status change keeps the id, so the row updates in place.
- A reordered step keeps its id.
- A reworded step gets a new id, and the old one drops out. That matches how a user sees it: a new step.
- The session id in the id avoids collisions, because `tasks.id` is globally unique.

Alternatives:
- Position only (`plan-0`, `plan-1`): a reorder or insert changes the meaning of every later row, and a user delete would hide whatever step later takes that index. Rejected.
- Position plus text hash: a reorder changes every id. Rejected.
- Text hash only: identical steps collide. Rejected, hence the occurrence index.

### 3. Status and explanation

Status maps one to one: `pending`, `in_progress`, `completed`. Any other value becomes `pending`, the same fallback the TodoWrite branch uses. `explanation` is a one-line note about why the plan changed. It is not a step property, and the panel has no place for plan-level text. The task `description` stays empty and `active_form` stays `None`. This can be revisited without migration.

### 4. Agent gating by the session row

`process_task_event` receives the Nergal session id and the database. The Codex branch looks up the session with `find_session` and runs only when `agent_id` equals `AgentId::codex()`. The session row, not the payload, says which agent owns the session. The payload `agent_id` is a separate signal, used in decision 7 to ignore sub-agent events. This is the same check `record_agent_thread_id` makes. A Claude session never reaches the branch, even if some tool were named `update_plan`.

### 5. Replacement semantics and the user's deletes

Each call replaces the list. Visible steps missing from the new plan are removed with a hard delete, not a tombstone. A tombstone would block the same step text from returning in a later plan, because the sync skips tombstoned ids and ids repeat by text. Tombstoned rows with the `codex-plan:` id prefix whose id is not in the incoming plan are also hard-deleted. Both deletes apply only to ids with the `codex-plan:` prefix, so tasks from other sources stay. A tombstone whose id is still in the plan stays, so a user delete holds while the step remains in the plan, and the step can return once the plan drops it.

Consequence for "Delete all" and "Clear completed": the user's deletes persist while the step stays in the plan. A later `update_plan` shows only steps that are new, reworded, or previously dropped. This is accepted: it matches how Claude TodoWrite sync treats user deletes, and it avoids the plan resurrecting rows the user cleared.

Alternative: tombstone dropped steps like TodoWrite does. Rejected for the resurrection block above.

Display order: the live event carries tasks in plan order. After a reload, `get_visible_tasks` orders by `created_at` in seconds, so a reordered plan may show in creation order. Accepted: reorders are rare, and the live view is correct.

### 6. Fallback if the hook does not fire

The rollout persists `function_call` response items for `update_plan` with the arguments as a JSON string. If the walk shows that the hook does not fire or has an unusable shape, a follow-up change can parse them in `rollout_tail.rs` and reuse `plan_tasks_from_input`. This change builds only the hook path. The pure function takes a `serde_json::Value` of the arguments, so it serves both paths.

### 7. Ignore sub-agent events by payload `agent_id`

Events whose payload `agent_id` is `Some` come from a sub-agent, per the existing convention in `server.rs`. The Codex branch ignores them and logs a `tracing::debug!` line. A thread-id equality gate was rejected: Codex's hook `session_id` is not verified to equal the thread id the rollout reports, and a wrong assumption would silently discard every plan on the main path. If Codex does not set `agent_id` for sub-agents, a sub-agent plan can replace the main plan. This is accepted and observed in walk W4.

### 8. Testable apply function

`apply_codex_plan(db: &Database, session_id, Vec<Task>) -> Vec<Task>` holds the database work: remove dropped rows, forget dropped tombstones, upsert non-tombstoned tasks, return the visible list in plan order. It is tested with `Database::open_in_memory`. The server branch only gates, parses, calls it and emits. The parser logs a debug line with a truncated `tool_input` when it returns `None`. `plan_tasks_from_input` returns `None` when `plan` is non-empty but yields no valid step; only a literal empty array clears the list. Occurrence counting uses the trimmed text.

## Risks / Trade-offs

- `update_plan` may be disabled by default in recent Codex versions (unverified). The panel then stays empty and the debug log shows no `update_plan` event, which looks like a hook problem. W1 first checks that Codex calls the tool; if it never does, record that the tool is off and that enabling it is the user's Codex setting.
- The hook path stays unverified until walk W1 on the built app, with FRI-652 installed and the hooks trusted. If the Tasks panel stays empty, rerun Nergal with `RUST_LOG=debug` and check the PostToolUse `tool_name` line. The rollout fallback becomes a follow-up change only if other hooks fire but `update_plan` does not reach PostToolUse; FRI-651 then stays In Review. The change does not edit the user's Codex configuration to probe this.
- After `/new` or `/resume` inside the Codex TUI, the panel follows whichever thread emits `update_plan`.
- Ordering: the live `tasks:update` is in plan order. `get_visible_tasks` orders by `created_at` in seconds, so after a reload, steps created in the same second have no defined order, and a reordered plan shows in creation order. Accepted.
- Hook shape differs from the assumption → tolerant parser plus a debug log line naming the tool; walk check W1 confirms it.
- Hook does not fire for `update_plan` in some Codex modes → fallback in decision 6.
- Hooks not installed or not trusted → FRI-652 installs them and the existing trust notice covers trust; W1 requires both.
- Long-lived completed steps linger until the next plan call → accepted, mirrors the agent's live plan.
- Hard delete removes rows that later reappear with a new `created_at` → harmless, only affects reload order.
