## Adversarial (opus)

### Important

- **[openspec/changes/codex-plan-tasks/tasks.md:23] `update_plan` puede venir apagado en Codex.**
  - Expectativa que rompe: W1 debe probar el único camino de la feature. Sus precondiciones son solo FRI-652 y los hooks confiados.
  - Escenario realista: el usuario instala los hooks y les da confianza. Aun así el panel queda vacío. Codex nunca llama `update_plan`, así que el hook no dispara.
  - Origen del dato: guías de terceros dicen que desde v0.152.0 la herramienta viene apagada (`tools.update_plan.enabled = false`). Es un supuesto sin verificar; no lo confirmé en la docs oficial ni en `~/.codex`.
  - Falta: `design.md` (Decision 1, Risks) no lo menciona. W1 no pide confirmar que la herramienta esté activa. Si no lo está, el debug log solo mostrará "no llega `update_plan`" y apunta mal al fallback del rollout.

- **[src-tauri/src/agents/codex/adapter.rs:649] Codex alimenta la lista de tareas, pero sigue declarando que no la soporta.**
  - El test exige que Codex no tenga `TASK_LIST`. Esta change hace que Codex llene el Tasks panel.
  - `openspec/specs/codex-adapter/spec.md:49` dice que `TASK_LIST` depende del mapeo empírico. Ese mapeo ahora existe y el flag no cambió.
  - Riesgo: el día que la UI filtre por `TASK_LIST`, como `PlanPanel` filtra por `PLAN_REVIEW`, el panel de Codex se oculta sin aviso.
  - Expectativa que rompe: un solo concepto, una sola fuente de verdad para las capacidades del agente.

**Conformidad con la spec:** todos los requirements y scenarios del delta tienen camino en el código y un test o paso de walk.
- `plan_tasks_tests.rs` cubre los 18 scenarios.
- El emit de `tasks:update` es walk-only, como la spec declara.
- Ninguna fila queda en "no encontrado".

**Reglas del proyecto:**
- No hay `unwrap`/`expect` fuera de tests.
- El único comentario nuevo (`tasks_costs.rs:93`) es WHY.
- No hay copy de UI, rutas de máquina ni atajos nuevos.

### Nits (max 5)

- **[src-tauri/src/hooks/server.rs:2224] El panel puede perder tareas que siguen en la DB.** El emit envía solo los pasos del plan, y `src/stores/hooks.ts:293` reemplaza la lista entera. Las tareas sin prefijo `codex-plan:` siguen en la DB pero desaparecen del panel hasta recargar. Hoy Codex no genera tareas de otro origen, así que el riesgo es bajo. El scenario "Other tasks of the session are untouched" se cumple solo en la DB.
- **[src-tauri/src/hooks/server.rs:2204] La herramienta se compara dos veces.** `codex_plan_applies` recibe el literal `"update_plan"`, y `process_task_event` ya filtró por nombre en la línea 2242. En producción ese parámetro nunca decide nada.
- **[openspec/changes/codex-plan-tasks/design.md] Dos nombres para la misma función.** El diagrama y la Decision 6 la llaman `plan_to_tasks`. El código usa `plan_tasks_from_input`.
- **[src-tauri/src/db/tasks_costs.rs:95] Los borrados no van en una transacción.** `delete_task_rows` ejecuta un DELETE por id. Si uno falla a mitad, el plan queda aplicado a medias y solo queda un `warn!`.
- **[src-tauri/src/agents/codex/plan_tasks.rs:14] Imports inconsistentes.** `HashSet` se importa arriba, pero `HashMap` se escribe con ruta completa en la línea.

### Verdict

PASS with Important findings

Fuentes (dato sobre `update_plan` y hooks de Codex, todas externas; la principal es la docs oficial):
- [Codex Hooks (oficial)](https://developers.openai.com/codex/hooks)
- [Codex hooks: config, events, Stop hook and trust review](https://aftergradient.com/guides/codex-hooks)
- [Codex CLI Hooks: Complete Guide](https://codex.danielvaughan.com/2026/04/15/codex-cli-hooks-complete-guide-events-policy-patterns/)
