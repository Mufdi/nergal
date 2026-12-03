**Review: `codex-plan-tasks` (FRI-651)**

Lo que confirmé en el código: el TodoWrite branch está en `server.rs:2198-2289`. El dispatch PostToolUse está en `server.rs:1667-1688` y no revisa el agente. El gate por `find_session` + `AgentId::codex()` replica `record_agent_thread_id` (`server.rs:1341`). `upsert_task` no toca `created_at` (`tasks_costs.rs:16`), `sha2` es dependencia y `Database::open_in_memory` existe (`db/mod.rs:204`). Las citas de `implementation.md` son correctas.

1. **high: la premisa central no está verificada y se comprueba al final.** (design §1 y §6, tasks 4.5)
   - Todo el cambio depende de que Codex dispare PostToolUse para `update_plan`. El binario local `codex-cli 0.173.0` tiene payloads de hook por tool: `post-tool-use.command.input` con `tool_response`, y el mensaje "tool … does not support hook input rewriting for payload". No hay evidencia de que el handler de `update_plan` emita hooks.
   - Los rollouts locales tampoco tienen ningún `function_call` de `update_plan`. Solo hay 3 menciones, todas en instrucciones de Plan Mode. Así que la forma del fallback tampoco está confirmada.
   - Con el orden actual (construir, después walk W1, y si falla un "follow-up change"), FRI-651 puede cerrarse con cero efecto visible.
   - Fix: agregar una task 0 antes del código. Con el Codex local, una entrada temporal en `~/.codex/hooks.json` que vuelque stdin al scratchpad, y pedirle a Codex un plan multi-step. Se registran `tool_name` y la forma de `tool_input`. Si el hook no dispara, el path de rollout entra en este mismo change. Eso respeta la decisión "fallback solo si el hook path falla": la falla se detecta antes, nada más.

2. **high: los tombstones del user ocultan para siempre en la sesión los steps futuros con el mismo texto.** (design §5, spec "A step deleted by the user stays hidden")
   - El id depende solo de `session + hash(texto) + ocurrencia`. Los tombstones de "Clear completed" (`tasks_costs.rs:24`) y de "Delete all" (`:44`) quedan vivos sin límite, y la sync los saltea igual que en `server.rs:2262-2266`.
   - Caso realista: el plan A termina con "Run tests" y el user hace Clear completed. El plan B, ya otra tarea, también trae "Run tests" con ocurrencia 0, que queda oculto. El panel muestra 2 de 3 steps, en silencio.
   - El design rechaza tombstonear los steps descartados justo porque "bloquearía que el mismo texto vuelva", pero los tombstones del user producen exactamente ese bloqueo.
   - Fix propuesto: hacer hard delete de los tombstones `codex-plan:` cuyo id ya no viene en el plan entrante. El delete del user se mantiene mientras el step siga en el plan, así que el scenario se cumple.
   - Esto contradice el interview answer "user tombstones untouched". La decisión, tal como está escrita, crea el bug, así que requiere confirmación del user.

3. **medium: los sub-agents de Codex comparten `NERGAL_SESSION_ID`.** (design §4)
   - El binario de Codex tiene hook events `subagent_start`/`subagent_stop`. Un `update_plan` de un sub-agent llega con el mismo session id de Nergal y reemplazaría la lista del padre, con hard deletes de por medio. La lista oscilaría entre los dos planes.
   - El gate solo mira `agent_id` del row. Gate barato: que el `session_id` del payload (thread id de Codex) coincida con `agent_internal_session_id` del row cuando esté seteado (lo persiste `record_agent_thread_id`, `server.rs:1325-1360`). Como mínimo, sumar un walk check con sub-agents.

4. **medium: la lógica de sync no tiene test.** (tasks 2.1 y 3.1)
   - El cálculo de ids descartados, el hard delete, el salto de tombstoned y la lista emitida en orden de plan quedan inline en `process_task_event`. Ese código no es testeable: lo dice el comentario de `server.rs:2358-2375`.
   - Por eso los scenarios "A dropped step is removed", "A step deleted by the user stays hidden", "the task with id I SHALL be gone" y "Unusable plan input changes nothing" solo se cubren por partes: `delete_task_rows` aislado más el mapper puro.
   - Fix: extraer `apply_codex_plan(db: &Database, session_id, Vec<Task>) -> Vec<Task>` y testearla con `open_in_memory`.
   - Las cláusulas "`tasks:update` SHALL be emitted" de los scenarios no son testeables. Hay que declararlo y llevarlas a walk.

5. **medium: un shape drift borra la lista entera.** (implementation.md, plan_tasks.rs)
   - Los items sin `step` string se saltean. Un `plan` no vacío con 0 items válidos (por ejemplo, una versión futura que use otra key) termina en `Some(vec![])`, y eso hace hard delete de todos los steps visibles en cada call.
   - Fix: devolver `None` cuando `plan` no está vacío pero no queda ningún step válido. Solo `plan: []` literal debe limpiar.

6. **medium-low: el diagnóstico de W1 no va a aparecer en el app construida.** (tasks 4.5)
   - W1 pide buscar la línea `tracing::debug!("PostToolUse: tool_name=…")` (`server.rs:1673`). Pero el filtro por defecto es `info` (`lib.rs:363-364`), así que en el `.deb` no se loguea nada.
   - Fix: el walk necesita `RUST_LOG=debug` (o un filtro equivalente), o directamente el probe del punto 1.

7. **low: orden de eventos.**
   - Los hooks de Codex son `async: true` (`setup.rs:113`) y el server procesa cada conexión en su propio `tokio::spawn` (`server.rs:382`), con un ancestry walk de latencia variable.
   - Dos `update_plan` muy seguidos pueden procesarse invertidos: el plan viejo pisa al nuevo hasta el próximo call. TodoWrite ya tiene la misma exposición. Aceptable, pero conviene anotarlo en Risks.

8. **low: "PostToolUse nunca muestra un plan rechazado" no está verificado.** (design §1)
   - El error "update_plan is a TODO/checklist tool and is not allowed in Plan mode" existe en el binario. No está confirmado que Codex suprima PostToolUse cuando el handler devuelve error; si no lo suprime, se mostraría un plan que Codex rechazó.
   - Fix: incluir un intento en Plan mode dentro del probe del punto 1.

9. **low: normalización inconsistente entre hash y ocurrencia.** (implementation.md)
   - El hash usa el texto trimmed, pero la ocurrencia cuenta "texto idéntico" sin decir qué normalización usa. "Run tests" y "Run tests " darían el mismo hash con n=0 los dos. Resultado: id duplicado, el segundo upsert pisa al primero y se pierde un row.
   - Fix: contar las ocurrencias sobre el mismo texto trimmed que entra al hash.

Seguridad: no hay escrituras al PTY ni shell. El texto de los steps entra a SQLite por `params!`. Sin hallazgos.

Rollback: no hay migración. Si se revierte el cambio, los rows `codex-plan:` quedan visibles como tasks stale hasta un Delete all. Es aceptable.

VERDICT: REVISE
