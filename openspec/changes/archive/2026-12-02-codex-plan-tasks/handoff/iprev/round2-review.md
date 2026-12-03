# Review round 2: `codex-plan-tasks` (FRI-651)

La mayoría de los hallazgos del round 1 quedaron resueltos. Queda un problema **high** que introdujo el propio fix del round 1: el thread gate. Por eso el veredicto es REVISE.

**Estado de los hallazgos del round 1:**

| # | Estado |
|---|---|
| 1 (premisa del hook sin verificar) | Parcial. Se mantiene en el walk por la decisión del user sobre el `fallback`. Ver el punto 2 abajo. |
| 2 (los tombstones del user ocultan para siempre) | ✅ Resuelto: design §5 y la interview answer `dropped_steps` ahora hacen hard delete de los tombstones `codex-plan:` que el plan ya no trae. |
| 3 (sub-agents) | ✅ Lo cubre el thread gate (design §7), pero el gate trae el punto 1 de abajo. |
| 4 (sync sin test) | ✅ Se extrae `apply_codex_plan` y se testea con `open_in_memory`. |
| 5 (un shape drift borra la lista) | ✅ Resuelto. |
| 6 (log de W1 invisible) | ✅ W1 ahora pide `RUST_LOG=debug`, que respeta `EnvFilter::try_from_default_env` (`src-tauri/src/lib.rs:363`). |
| 7 (orden de eventos) | ❌ Sin cambios. Ver el punto 4 abajo. |
| 8 (plan rechazado en Plan mode) | ✅ Lo cubre el walk W5. |
| 9 (normalización trim) | ✅ Resuelto. |

**Hallazgos nuevos o pendientes:**

1. **high: el thread gate supone, sin verificarlo, que el `session_id` del hook de Codex es igual al thread id que guarda el rollout.** (design §7, implementation.md "server.rs" Gate, tasks 3.2)
   - `agent_internal_session_id` de una sesión Codex sale de `session_meta.id` del rollout.
     - El rollout tail emite `AgentThreadId` apenas se engancha (`src-tauri/src/agents/codex/rollout_tail.rs:280`) y `record_agent_thread_id` lo persiste (`src-tauri/src/hooks/server.rs:1325-1360`).
     - Esto pasa al lanzar la sesión, antes del primer `update_plan`. En la práctica la rama "sin thread id guardado, se acepta" casi nunca aplica.
   - Hoy ningún código del repo compara el `session_id` del payload de un hook de Codex con ese thread id. `session_id_for_internal_id` solo se usa en `server.rs:1346` con el id del rollout.
   - Si el formato difiere, o si Codex manda otro id, cada `update_plan` se descarta en silencio.
   - El plan no pide ningún log cuando el gate rechaza un evento (implementation.md solo pide un `tracing::debug!` para el caso `None` del parser).
     - Entonces W1 sale mal diagnosticado: la línea `PostToolUse: tool_name=update_plan` (`server.rs:1673`) aparece y uno concluye que el hook funciona, cuando el panel queda vacío por el gate.
   - Fix:
     - Que el gate rechazado emita `tracing::debug!` con el `payload session_id` y el thread id guardado.
     - W1 tiene que comparar los dos ids en una sesión Codex normal antes de declarar que el hook path funciona o falla.

2. **medium: W1 pide anotar la forma de `tool_input`, pero ningún log la muestra; y el probe se puede hacer antes de construir.** (tasks 4.5, design Risks y §6)
   - El debug existente solo loguea `tool_name` (`server.rs:1673`). El debug del parser cuando devuelve `None` no dice qué contenido lleva.
   - Fix: el debug del caso `None` tiene que incluir `tool_input` truncado.
   - Design Risks dice "the change does not edit the user's Codex configuration to probe this". Pero no hace falta tocar esa config:
     - El app instalado ya registra PostToolUse con matcher `*` (`src-tauri/src/agents/codex/setup.rs:94-114`).
     - `FrontendHookEvent` ya lleva `tool_name` y `tool_input` en los eventos `post_tool_use` (`server.rs:68-79`).
     - Correr el app actual con `RUST_LOG=debug` y pedirle a Codex un plan multi-step confirma o descarta la premisa central sin código y sin editar `~/.codex/hooks.json`.
   - Esto no cambia la decisión del `fallback` (se sigue decidiendo según si el hook path falla). Solo adelanta el walk antes de construir, para no cerrar FRI-651 con cero efecto visible.

3. **medium-low: con el thread gate, una sesión Codex que cambia de conversación deja en el panel un plan viejo que ya no se actualiza.** (design §7, Risks)
   - Si el user hace `/new` o `/resume` dentro de la TUI, el bound thread no cambia. `thread_watch` lo marca `OtherThread` (`src-tauri/src/agents/codex/thread_watch.rs:63-67`) y aparece el aviso de `src/components/session/CodexThreadNotice.tsx:18-19`.
   - Desde ese momento el gate descarta todos los `update_plan`, y el panel muestra el último plan del thread original como si siguiera vivo.
   - Concuerda con la postura del producto ("vuelve a la conversación original"), pero falta anotarlo en Risks y cubrirlo con un walk check o un test del gate.

4. **low: no se atendió el punto 7 del round 1, el orden de eventos.** (design Risks)
   - Los hooks de Codex son `async: true` (`setup.rs:110`) y cada conexión corre en su propio `tokio::spawn` (`server.rs:382`).
   - Si dos `update_plan` seguidos llegan en orden inverso, el panel queda con el plan anterior. Si era el último call del turno, queda así hasta el próximo plan.
   - Con anotarlo en Risks alcanza.

5. **low: hay scenarios con efecto en DB asignados solo a tests puros.** (tasks 1.1 y 2.1)
   - En "A reworded step becomes a new task", la cláusula "the task with id I SHALL be gone" no se puede verificar en `plan_tasks_from_input`.
   - En "An empty plan clears the list", "S SHALL show no tasks" depende de `apply_codex_plan` con un `vec![]`.
   - Los dos tienen que estar también en 2.1.
   - La forma `tool_input.arguments` (design §1, implementation.md) no tiene scenario ni test.

6. **low: design §4 interpreta mal el campo `agent_id` del payload.**
   - En `HookEvent::PostToolUse` (`src-tauri/src/hooks/events.rs:87-90`), `agent_id`/`agent_type` es el id del sub-agent (convención de CC), no el tipo de agente.
   - El server lo usa así: `agent_id: None` marca el ExitPlanMode top-level (`server.rs:1447`, `:1458`).
   - Si Codex llena `agent_id` en los tool calls de un sub-agent, sería una señal más directa que comparar thread ids, y mitigaría el punto 1. Como mínimo, hay que corregir la justificación y agregar `agent_id` a lo que W4 observa.

7. **low: el hard delete de "visible rows missing from the plan" no se limita al prefijo `codex-plan:`.** (implementation.md, `apply_codex_plan`)
   - El de los tombstones sí lo tiene. Hoy una sesión Codex no tiene otra fuente de tasks, así que no hay daño.
   - Limitar los dos deletes al mismo prefijo lo deja simétrico y defensivo ante cualquier fuente futura.

8. **nit: los tests van dentro del módulo, contra la convención del repo.** (tasks 1.1)
   - tasks 1.1 pone los tests dentro de `plan_tasks.rs`.
   - El módulo codex usa archivos `*_tests.rs` declarados con `#[path]` (`src-tauri/src/agents/codex/mod.rs:29-31`).

**Citas verificadas:**
- Coinciden con el código: `process_task_event` en `server.rs:2187`, el arm de PostToolUse en `:1667-1688`, `find_session` en `src-tauri/src/db/sessions.rs:47`, `AgentId::codex()` en `src-tauri/src/agents/mod.rs:74`, `open_in_memory` en `src-tauri/src/db/mod.rs:204`, `sha2` en `src-tauri/Cargo.toml:43`, `Task` en `src-tauri/src/tasks/mod.rs` y el listener en `src/stores/hooks.ts:290-296`.
- El frontend no necesita cambios: `TasksIsland` hidrata con `get_tasks` y no filtra por agente.

**Seguridad:** no hay escrituras al PTY ni shell. El texto de los steps entra a SQLite con `params!`. Sin hallazgos.

**Rollback:** no hay migración. Si se revierte, los rows `codex-plan:` quedan hasta un Delete all. Es aceptable.

VERDICT: REVISE
