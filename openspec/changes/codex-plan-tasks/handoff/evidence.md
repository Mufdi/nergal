## Builder evidence (codex-plan-tasks)

- cargo clippy --all-targets -- -D warnings: clean (only a preexisting unused-dependency warning, pulldown-cmark, from the manifest)
- cargo test: 2086 passed, 0 failed, 5 ignored (includes the 23 locked plan_tasks tests)
- rustfmt --edition 2024 --config skip_children=true --check on plan_tasks.rs, tasks_costs.rs, server.rs: clean
- pnpm exec tsc --noEmit: no output (pass)
- pnpm test: 125 files, 1340 tests passed
- Locked test file hash unchanged: fed876562d9db4c6f633330d6d1a4b455ac1f569
- openspec validate codex-plan-tasks: see report
- Spec wording aligned: `get_tasks` -> `get_visible_tasks` in specs/codex-adapter/spec.md and tasks.md 2.1
- Deviation: process_task_event gained a payload_agent_id parameter; the update_plan branch lives in a new helper apply_codex_update_plan, called at the top of process_task_event. The TodoWrite block is untouched. The TaskCreate call site passes None.
- Open walk tasks: 4.5 to 4.9

## Orchestrator gates (2026-12-02)

work-gates.sh 1836a7be: 6a-6d PASS, Red lock PASS. Orchestrator checked task 3.3: the TodoWrite/TaskCreate/TaskUpdate branches only gained the new None argument. Comment audit (4.4): one WHY doc comment on delete_task_rows.

## Review fixes

- update_plan-off risk added to design.md (Decision 1, Risks) and W1 (task 4.5) now confirms Codex calls the tool first.
- Codex declares TASK_LIST (adapter.rs flags and test); delta MODIFIES the codex-adapter capabilities requirement. No UI consumer of TASK_LIST besides the type list in src/stores/agent.ts.
- tasks:update now emits non-plan visible tasks plus the plan tasks; delete_task_rows runs in one transaction; HashMap import unified; design.md name fixed.
- codex_plan_applies keeps its tool-name argument: the locked plan_tasks_tests.rs calls it with it.
- Gates: cargo clippy --all-targets -D warnings clean; cargo test 2086 passed, 0 failed; rustfmt on touched files; tsc clean; pnpm test 1340 passed; openspec validate valid (one pre-existing length warning).
