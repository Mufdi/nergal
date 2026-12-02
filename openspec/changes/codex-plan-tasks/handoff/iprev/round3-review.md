## Review round 3: `codex-plan-tasks` (FRI-651)

**Estado de los hallazgos del round 2:**

| # | Estado |
|---|---|
| 1 (thread gate sin verificar) | ✅ Resuelto. Se reemplazó por un gate según el `agent_id` del payload. El schema `post-tool-use.command.input` embebido en el binario local `codex-cli 0.173.0` declara `agent_id` y `agent_type` como opcionales, igual que CC. Eso respalda decision 7. |
| 2 (probe antes de construir, log de `tool_input`) | Parcial. Ya existe el debug con `tool_input` truncado. El probe sigue al final (W1). Ver el punto 1, que cambia el diagnóstico. |
| 3 (`/new` y `/resume`) | ✅ Está anotado en Risks (design.md:92). |
| 4 (orden de eventos) | ❌ Sigue sin anotarse. Es el tercer round. |
| 5 (scenarios con efecto en DB asignados a tests puros) | Parcial. Ya hay scenario para `arguments`. "An empty plan clears the list" y la cláusula "id I SHALL be gone" siguen fuera de 2.1. |
| 6 (interpretación de `agent_id`) | ✅ Resuelto. |
| 7 (prefijo simétrico en los deletes) | ✅ Resuelto. |
| 8 (convención `*_tests.rs`) | ✅ Resuelto. `#[path]` desde `plan_tasks.rs` resuelve al mismo directorio, como en `hook_trust.rs:306`. |

**Hallazgos:**

1. **high: Nergal nunca instala los hooks de Codex, así que la premisa "PostToolUse ya llega a `process_task_event`" es falsa para una instalación normal.** (design.md Context línea 5, Risks línea 96; tasks 4.5)
   - `run_codex_setup` (`src-tauri/src/agents/codex/setup.rs:23`) es lo único que escribe `~/.codex/hooks.json` con matcher `*`. **No tiene ningún caller**: solo aparece el re-export en `src-tauri/src/agents/codex/adapter.rs:629`.
   - No existe `setup_agent` en el código, aunque `openspec/specs/codex-adapter/spec.md:24-26` lo exige. `main.rs` y `hooks/cli.rs` no mencionan codex. `setup::run` (`src-tauri/src/setup.rs:247`) solo escribe la config de CC.
   - Risks línea 96 dice que el trust notice cubre el caso "hooks bloqueados". Con los hooks ausentes, `classify` devuelve `Unknown` (`src-tauri/src/agents/codex/hook_trust.rs:66-67`). El notice solo aparece con `needs_attention` (`src/stores/agent.ts:57-58`), así que el usuario no ve ningún aviso.
   - Consecuencia: W1 va a fallar por un problema de instalación, no por cómo se comporta Codex con `update_plan`. Según tasks 4.5, eso activa el fallback de rollout por una razón equivocada, o deja una feature que no funciona para ningún usuario que no haya editado `hooks.json` a mano.
   - No reabre la decisión `fallback`, pero sí exige que el plan:
     - (a) corrija la Context y la línea 96 de Risks;
     - (b) ponga como precondición de W1 que `~/.codex/hooks.json` tenga la entrada `nergal hook send post-tool` confiable y habilitada, y que el feature `hooks` esté activo;
     - (c) le pregunte al user cómo llegan los hooks a un usuario real: llamar a `run_codex_setup` edita la config de Codex del usuario, cosa que design línea 91 descarta explícitamente. Si la respuesta es "no se instalan", el path de hooks es inútil en producción y el path de rollout (decision 6) deja de ser un fallback y pasa a ser el único que funciona. Eso le corresponde decidirlo al user, no a un default silencioso.

2. **medium: W1 no distingue las cuatro causas de un panel vacío.** (tasks 4.5)
   - Las causas posibles: hooks no instalados (punto 1), hooks sin trust, `update_plan` que no dispara PostToolUse, o el gate de sub-agent que descarta el evento porque Codex llena `agent_id` también en el thread principal.
   - Decision 7 rechazó el thread gate porque "una suposición equivocada descarta todo en silencio". El gate de `agent_id` tiene el mismo modo de falla si Codex llena `agent_id` en el thread principal. Tiene log, pero W1 solo pide mirar la línea `PostToolUse: tool_name=update_plan` (`src-tauri/src/hooks/server.rs:1673`), que aparece en todos los casos menos el primero.
   - Fix: W1 tiene que mirar también los debug lines del parser y del gate, y registrar si el payload principal trae `agent_id`.

3. **low: el orden de eventos sigue sin estar en Risks.** (design Risks; tercer round)
   - Los hooks son `async: true` (`src-tauri/src/agents/codex/setup.rs:113`). Si dos `update_plan` se procesan invertidos, queda el plan viejo hasta el próximo call.
   - Con una línea en Risks alcanza.

4. **low: dos scenarios con efecto en DB siguen asignados solo al parser puro.** (tasks 1.1 y 2.1)
   - "An empty plan clears the list" (que S quede sin tasks) es el único path que borra todo, y depende de `apply_codex_plan(db, s, vec![])`.
   - La cláusula "the task with id I SHALL be gone" de "A reworded step becomes a new task" necesita la DB.
   - Los dos tienen que estar en 2.1.
   - Además, los tests de `apply_codex_plan` necesitan sembrar un workspace y un row de sesión antes del upsert. `open_in_memory` activa `foreign_keys=ON` (`src-tauri/src/db/mod.rs:206`) y `tasks.session_id` es FK (`migrations/031_session_child_fk_cascade.sql:23`). En producción los errores se tragan con `let _`, así que un fixture sin sesión daría un test rojo engañoso.

5. **low: el gate helper de tasks 3.1 no aparece en implementation.md.**
   - implementation.md (sección server.rs) describe el gate inline. tasks 3.1 pide un helper puro con tres argumentos.
   - Fix: definir en implementation.md su nombre y ubicación, para que el test-writer y el implementer apunten al mismo símbolo.

**Citas verificadas:**
- `process_task_event` en `server.rs:2187`, TodoWrite en `:2198-2289`, el arm PostToolUse en `:1667-1688`, la convención `agent_id: None` en `:1447` y `:1459`, `find_session` y el patrón de `record_agent_thread_id` en `:1325-1360`.
- `upsert_task` sin tocar `created_at` (`tasks_costs.rs:16`), `get_tombstoned_task_ids` (`:82-91`), el listener en `src/stores/hooks.ts:290-296`.
- El rollout tail no sintetiza eventos PostToolUse, así que no hay riesgo de procesar el mismo plan dos veces.

**Seguridad:** no hay escrituras al PTY ni shell. El texto de los steps entra a SQLite con `params!`. Sin hallazgos.

**Rollback:** no hay migración. Los rows `codex-plan:` quedan hasta un Delete all. Es aceptable.

VERDICT: REVISE
