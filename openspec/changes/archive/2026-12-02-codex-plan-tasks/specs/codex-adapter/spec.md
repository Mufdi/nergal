## MODIFIED Requirements

### Requirement: Codex adapter capabilities exclude plan review

`CodexAdapter::capabilities()` SHALL declare at minimum: `ASK_USER_BLOCKING`, `TOOL_CALL_EVENTS`, `STRUCTURED_TRANSCRIPT`, `SESSION_RESUME`, `TASK_LIST`. The flags `RAW_COST_PER_MESSAGE` and `ANNOTATIONS_INJECT` SHALL be set based on empirical schema mapping during the spike. The flag `PLAN_REVIEW` SHALL NOT be declared.

#### Scenario: Plan panel hidden for Codex

- **WHEN** the active session's `agent_id == 'codex'`
- **THEN** `<PlanPanel>` SHALL return null (per foundation capability gating)
- **AND** `submit_plan_decision` on this adapter SHALL return `Err(NotSupported(PLAN_REVIEW))`

#### Scenario: Codex declares the task list capability

- **WHEN** `CodexAdapter::capabilities()` is read
- **THEN** the flags SHALL contain `TASK_LIST`

## ADDED Requirements

### Requirement: Codex update_plan fills the session task list

The system SHALL treat each PostToolUse hook event with `tool_name` `update_plan` from a Codex session as a full replacement of that session's task list. Each plan step SHALL become one task, in plan order. The step text SHALL be the task subject. The step status SHALL map `pending`, `in_progress` and `completed` to the task statuses of the same name. The `explanation` field SHALL be ignored. A step that no longer appears in the new plan SHALL be removed from the list. A step the user deleted SHALL stay hidden while the plan still contains it. A user-deleted step that the plan drops SHALL be forgotten, so it can return in a later plan. The system SHALL NOT apply this behavior to sessions whose agent is not Codex, nor to events whose payload carries an `agent_id` (sub-agent events). A `plan` array that is non-empty but has no valid step SHALL change nothing. Only an empty `plan` array SHALL clear the list. Identical step text SHALL be compared after trimming.

Task ids SHALL be derived from the session id, the step text and the occurrence count of identical text in the same plan. A status change SHALL keep the id of the step. A change of step text SHALL produce a new id.

#### Scenario: Plan replaces the task list

- **GIVEN** Codex session S with no tasks
- **WHEN** PostToolUse arrives with `tool_name` `update_plan` and `plan` `[{"step":"Read code","status":"completed"},{"step":"Write test","status":"in_progress"},{"step":"Fix bug","status":"pending"}]`
- **THEN** S SHALL have three tasks with subjects "Read code", "Write test", "Fix bug" in that order
- **AND** their statuses SHALL be completed, in_progress and pending
- **AND** (walk only) `tasks:update` SHALL be emitted for S with those three tasks

#### Scenario: A status change keeps the task identity

- **GIVEN** S has the three tasks above
- **WHEN** a second `update_plan` arrives with "Write test" `completed` and "Fix bug" `in_progress`
- **THEN** the task ids of the three steps SHALL equal their ids from the first call
- **AND** the statuses SHALL be completed, completed and in_progress

#### Scenario: A dropped step is removed

- **GIVEN** S has tasks "Read code", "Write test", "Fix bug"
- **WHEN** `update_plan` arrives with only "Read code" and "Write test"
- **THEN** S SHALL show two tasks
- **AND** "Fix bug" SHALL NOT appear in `get_visible_tasks` for S

#### Scenario: A reworded step becomes a new task

- **GIVEN** S has the task "Fix bug" with id I
- **WHEN** `update_plan` arrives with "Fix the login bug" at the same position
- **THEN** S SHALL show "Fix the login bug" with an id different from I
- **AND** the task with id I SHALL be gone

#### Scenario: Identical step text gets distinct ids

- **WHEN** `update_plan` arrives with two steps both named "Run tests"
- **THEN** S SHALL show two tasks with distinct ids

#### Scenario: A step deleted by the user stays hidden

- **GIVEN** S shows "Fix bug" and the user deletes it from the Tasks panel
- **WHEN** a later `update_plan` still contains "Fix bug"
- **THEN** "Fix bug" SHALL NOT reappear in the Tasks panel

#### Scenario: A deleted step that the plan drops can return

- **GIVEN** the user deleted "Fix bug" and a later `update_plan` dropped it
- **WHEN** a further `update_plan` contains "Fix bug" again
- **THEN** "Fix bug" SHALL appear in the Tasks panel

#### Scenario: Whitespace around step text does not split identity

- **WHEN** `update_plan` arrives with steps "Run tests" and " Run tests " in one plan
- **THEN** the two tasks SHALL get occurrence indexes 0 and 1 of the same trimmed text and distinct ids

#### Scenario: A plan with no valid step changes nothing

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with `plan` `[{"status":"pending"}]`
- **THEN** S SHALL keep its two tasks

#### Scenario: An empty plan clears the list

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with `plan` `[]`
- **THEN** S SHALL show no tasks

#### Scenario: A sub-agent event is ignored

- **GIVEN** Codex session S has two tasks
- **WHEN** `update_plan` arrives with a payload `agent_id` of "worker-1"
- **THEN** S's task list SHALL stay unchanged

#### Scenario: Plan arguments nested in an arguments string

- **WHEN** PostToolUse for `update_plan` carries `tool_input` `{"arguments":"{\"plan\":[{\"step\":\"Read code\",\"status\":\"pending\"}]}"}`
- **THEN** the system SHALL map one task "Read code" with status pending

#### Scenario: Other tasks of the session are untouched

- **GIVEN** S has a task with an id that lacks the `codex-plan:` prefix
- **WHEN** `update_plan` arrives with a plan that does not contain it
- **THEN** that task SHALL remain in S

#### Scenario: Task ids do not collide across sessions

- **GIVEN** Codex sessions S1 and S2
- **WHEN** both receive `update_plan` with the step "Read code"
- **THEN** the two tasks SHALL have different ids

#### Scenario: Plan arguments given as a JSON string

- **WHEN** PostToolUse for `update_plan` carries `tool_input` as a JSON string with a `plan` array
- **THEN** the system SHALL map the steps as if `tool_input` were the object

#### Scenario: Unusable plan input changes nothing

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with no `plan` array
- **THEN** S SHALL keep its two tasks
- **AND** (walk only) no `tasks:update` SHALL be emitted

#### Scenario: Unknown status falls back to pending

- **WHEN** a plan step carries the status "blocked"
- **THEN** its task SHALL have the status pending

#### Scenario: Claude Code sessions are not affected

- **GIVEN** a Claude Code session C
- **WHEN** PostToolUse arrives with `tool_name` `update_plan`
- **THEN** C's task list SHALL stay unchanged
- **AND** TodoWrite, TaskCreate and TaskUpdate for C SHALL behave as before

### Requirement: Codex launches enable the update_plan tool

Codex CLI 0.152 and later ship the `update_plan` tool disabled; the config key `tools.update_plan.enabled` turns it on. Nergal SHALL launch every Codex session (fresh, `resume <id>`, `resume --last` and the `resume` picker) with the argument pair `-c tools.update_plan.enabled=true`, placed before the `resume` subcommand. Nergal SHALL NOT pass the pair when the user's Codex config explicitly sets `tools.update_plan.enabled` to the boolean `false`, whether as a `[tools.update_plan]` table, as dotted keys, or as an inline table. The config file is `$CODEX_HOME/config.toml` when `CODEX_HOME` is set and non-empty, else `~/.codex/config.toml`. A missing, unreadable or malformed file, an absent key, or a non-boolean value SHALL give the pair. Nergal SHALL read only that key, SHALL NOT log the file content, and SHALL NOT edit the file.

#### Scenario: A fresh launch enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a fresh Codex session launches
- **THEN** the argv SHALL contain `-c` followed by `tools.update_plan.enabled=true` exactly once

#### Scenario: A resume enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a Codex session launches with `resume <id>`, `resume --last` or the `resume` picker
- **THEN** the argv SHALL contain the pair exactly once, before `resume`

#### Scenario: An explicit opt-out is respected

- **GIVEN** the Codex config contains `[tools.update_plan]` with `enabled = false`, or `tools.update_plan.enabled = false`, or `update_plan = { enabled = false }` under `[tools]`
- **WHEN** a Codex session launches in any mode
- **THEN** the argv SHALL NOT contain `-c`

#### Scenario: A missing or malformed config enables update_plan

- **GIVEN** the config file is missing, empty, malformed TOML, lacks the key, or sets it to `"false"` as a string
- **WHEN** a Codex session launches
- **THEN** the argv SHALL contain the pair

#### Scenario: CODEX_HOME decides the config path

- **GIVEN** `CODEX_HOME` is `/cx` and the home directory is `/u`
- **WHEN** the config path is resolved
- **THEN** it SHALL be `/cx/config.toml`; with an empty `CODEX_HOME` it SHALL be `/u/.codex/config.toml`
