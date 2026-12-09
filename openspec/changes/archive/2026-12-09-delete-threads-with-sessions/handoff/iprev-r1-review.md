Warning: no stdin data received in 3s, proceeding without it. If piping from a slow command, redirect stdin explicitly: < /dev/null to skip, or wait longer.
Las rutas de borrado que lista el plan coinciden con el código, y casi todas las líneas citadas son correctas. Hay cuatro problemas que corregir antes de implementar.

1. **high**: el sweep corre en una segunda instancia (design D3, implementation Plan paso 5, `src-tauri/src/lib.rs:386`). Single-instance mata esa instancia recién en `setup` (`lib.rs:240`, `lib.rs:483`). Un clic en el launcher o un `nergal://` abre la DB y ejecuta el sweep con la app viva. No hay `busy_timeout` en el repo, así que las escrituras de la instancia viva pueden fallar con `SQLITE_BUSY`. Así, el argumento de D3 ("Startup runs before any session is created in this process") no se sostiene. Fix: correr el sweep dentro de `setup`.

2. **high**: falta el emit en la rama parcial de `delete_workspace` (Plan paso 4, `src-tauri/src/commands/workspaces_sessions.rs:347-358`). Esa rama borra `removed_ids` y después retorna `Err(...)`. Con "after a successful DB deletion" el emit se pierde y la UI queda stale. El plan y las tasks deben exigir el emit antes del `Err`.

3. **medium**: la poda del open-thread map tiene una race (Plan paso 6, tasks 3.3, `src/stores/crossSession.ts:170-201`). Si `crossmsg:new` asigna un thread nuevo mientras carga la lista, la poda lo borra por no estar en el snapshot. Además, las cargas de `refresh()` no esperan su respuesta: una respuesta vieja puede reponer threads ya borrados. Fix: payload `{ thread_ids }` en `crossmsg:threads-deleted` y podar solo esos ids.

4. **medium**: se pueden crear orphans después del borrado (spec "Threads are deleted with their sessions", `src-tauri/src/mcp/messaging.rs:453`). `send_to_session` valida el target contra `live_ptys`, no contra la tabla `sessions`. Tampoco valida que el `sender` tenga fila. El `delete_workspace` del backend nunca llama `agents.forget_session`; el `live_ptys` del target solo se limpia cuando el PTY muere (`src-tauri/src/agents/state.rs:676`). Mientras tanto, un send crea un thread con un participante borrado, y la UI lo muestra hasta el siguiente arranque. Fix: rechazar en `record_cross_session_send` si `sender` o `to` no tienen fila. Como mínimo, documentar que el sweep es el único backstop.

5. **medium**: el emit queda sin cobertura real (tasks 3.2). Un helper puro sobre el count no prueba que los tres commands emitan. Mejor seguir el patrón de `rename_session_inner` (`src-tauri/src/commands/workspaces_sessions.rs:793`): un `_inner` con `SessionDelivery` y un fake que registre los emits.

6. **medium**: el test de rollback está mal especificado (tasks 1.1, "simulate the failure through the transaction helper"). No dice cómo provocar el fallo. Propuesta: un trigger de test `BEFORE DELETE ON sessions` con `RAISE(ABORT)`, y verificar que el thread y sus mensajes siguen ahí.

7. **low**: el test "Closing a session keeps its threads" es tautológico (tasks 1.1). La DB no tiene una ruta de "close", así que el test no ejercita nada. Debería pasar por la ruta real de salida del PTY o del cambio de status.

8. **low**: el texto de la requirement modificada contradice el cambio (`specs/cross-session-history-ui/spec.md`). "reviewable at any time, independent of whether the involved sessions are still active" sigue igual. Agregar la excepción: hasta que se borre un participante.

9. **low**: el sweep se puede saltar threads con `participants` corrupto en silencio (`src-tauri/src/db/cross_session.rs:31`). Si el JSON no parsea, `unwrap_or_default()` deja la lista vacía y el sweep nunca borra ese thread. Basta un `tracing::warn` o documentarlo como decisión.

10. **low**: no hay rastro de lo borrado (Risks, D3). El borrado es irreversible y revertir el código no recupera datos. Loguear los ids de los threads borrados por el sweep y por cada borrado, no solo el count.

11. **low**: una cita está corrida (implementation "Verified codebase facts"). `deleting_session_cascades_summary_and_transcript` no está en `src-tauri/src/db/mod.rs:556`, que es una línea vacía. Los `delete_session` de la zona están en `:566`/`:590`. El resto de las citas coincide con el código.

Verificado sin problemas:
- `cross_session_messages.thread_id` tiene FK sin cascade (`src-tauri/migrations/028_cross_session.sql:34`), así que el orden "messages then threads" es obligatorio, y el plan lo respeta.
- No hay otro `DELETE FROM sessions` en producción.
- Los requeue sobre ids borrados actualizan 0 filas (`src-tauri/src/db/cross_session.rs:383`).
- Las notas en memoria están indexadas por sesión, no por thread.

VERDICT: REVISE
