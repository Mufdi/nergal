Hice la revisión en modo read-only: leí todos los artifacts del change y contrasté sus claims con el código citado. Encontré 15 issues: 4 high, 7 medium y 4 low. Los high son: la query de mensajes leería `thread_ids` viejos, la liveness se refrescaría con eventos que no existen, `G` sin los guards del leader y un open path que no reanuda la sesión. Con esto, el plan no está listo para construir.

1. **High: la query de mensajes usa `thread_ids` viejos.** Afecta a design D2, implementation Plan §3 y `src/stores/crossSession.ts:142-150`. `refresh()` lanza la carga de la lista y la de mensajes en paralelo. Los mensajes saldrían de `thread_ids` del atom anterior, así que un thread nuevo de la conversación no aparece en el detail. Fix: resolver los mensajes por conversation key en el backend, o encadenar el fetch después de que cargue la lista.

2. **High: `crossmsg:new` no puede derivar el conversation key.** Afecta a implementation Plan §3 y `src/stores/crossSession.ts:170-195`. El payload trae solo `thread_id/from/to` (`src-tauri/src/mcp/messaging.rs:536`). En un thread de 3+ participantes, el key `{from,to}` es incorrecto. En un thread nuevo, ese key todavía no está en el atom. Fix: agregar `participants` (o el key) al payload, o resolver el key después del refresh.

3. **High: la liveness depende de eventos que no existen.** Afecta a design D3, Risks e implementation Plan §3. `session:start/end` salen de hooks del agente (`src-tauri/src/hooks/server.rs:1663,1708`), no de la vida del PTY. Además el frontend no los escucha. `mark_live`/`mark_dead_if` (`src-tauri/src/pty.rs:1551,1569,1822`) no emiten ningún evento. Los dots y los colores quedan stale hasta el próximo `crossmsg:*`. Fix: emitir un evento de liveness en esos puntos del PTY.

4. **High: `G` no cumple el contrato de §8.** Afecta a spec "Go to the other session" y `docs/patterns.md:449-456`. Falta bailar con `leaderPendingAtom`, `e.defaultPrevented` y Shift. `leader g` ya existe (Focus Worktree Request, `src/stores/shortcuts.ts:562`). Con el panel enfocado, `Ctrl+Space g` dispararía las dos acciones.

5. **High: `G` cita el primitive de apertura equivocado.** Afecta a implementation "Session switching" y D5. `openSessionAction` (`src/stores/sessionPlacement.ts:9`) se salta `resolveSessionOpen`. El sidebar usa `useOpenSession` (`src/components/layout/useSidebarController.ts:43`): transcript para sesiones completed, launch mode `continue` para idle, y foco. Con `openSessionAction`, una sesión no viva arrancaría sin `continue`, o sea sin reanudar su conversación.

6. **Medium: la conversación pierde el mark-seen y el unread.** Afecta a la spec "Conversation row content" y a `CrossSessionPanel.tsx:92-104,285-287,320`. `cross_session_mark_seen` recibe un solo `thread_id`. El plan no dice qué threads se marcan al abrir una conversación, y la spec de row omite el dot de unread que existe hoy. Riesgo: el badge del SessionRow no se limpia si un thread más viejo tiene mensajes sin ver.

7. **Medium: "threads oldest first" puede dejar el mensaje más nuevo en el medio.** Afecta a D2 y a la spec "Conversation detail". Un send con `thread_id` explícito reabre un thread viejo (`src-tauri/src/db/cross_session.rs:520-590`). Ordenado por `created_at`, ese mensaje no queda abajo. Fix: ordenar los threads por su último mensaje.

8. **Medium: el set de participantes de un thread puede crecer.** Afecta a la spec "Conversations group..." y a `src-tauri/src/db/cross_session.rs:621-626`. Si `{A,B}` suma a C, el thread se mueve a otra fila. El key abierto `A|B` queda mostrando solo los threads viejos, y el plan no define cómo se recupera. Fix: después de cada carga de la lista, podar las entradas del map cuyo key ya no aparece.

9. **Medium: el handler de `threads-deleted` no tiene una traducción definida.** Afecta a implementation Plan §3 y `src/stores/crossSession.ts:198-215`. El map pasaría a guardar keys, pero el evento trae `thread_ids`. El plan no dice cómo se mapea thread a key cuando los threads ya se borraron. El mismo prune por key ausente (punto 8) cubriría este caso.

10. **Medium: el fetch de mensajes no tiene request token.** Afecta a implementation Plan §3. Un fetch viejo del mismo key, con menos threads, puede sobrescribir uno más nuevo. Fix: agregar un token como el de `loadCrossSessionThreads`.

11. **Medium: la spec queda con requirements contradictorios después del archive.** Afecta a proposal "Modified Capabilities". La spec main "Each session keeps its own open thread" (`openspec/specs/cross-session-history-ui/spec.md:41-66`) habla de threads. FRI-659 no toca ese requirement, así que este change puede pasarlo a MODIFIED sin chocar.

12. **Medium: hay 4 suites de tests existentes que se rompen y no están en tasks.** Son `crossSessionThreadScope`, `crossSessionThreadSwitch`, `crossSessionThreadsDeleted` y `crossSessionThreadsDeletedReview`, todas en `src/stores/`. Todas asumen thread ids en el map. Tampoco hay tests para los guards de `G`, el mark-seen multi-thread, el key en 3-party, el reopen de un thread viejo ni los eventos de liveness.

13. **Low: el key handling de `G` contradice el comentario del propio panel.** La spec exige `event.code` y el panel dice que `code` no es confiable (`CrossSessionPanel.tsx:128-132`). Fix: aceptar `KeyG` o `e.key === "g"` y verificarlo en el walk.

14. **Low: el threshold de 48 px es igual al paso de ↑.** D4 usa 48 px y ↑ hace scroll de 48 px (`CrossSessionPanel.tsx:159-162`). Tras un solo ↑, un mensaje nuevo devuelve la vista al fondo. Fix: usar un threshold estricto o menor.

15. **Low: cuatro detalles menores.**
    - Preview a 120 chars: debe cortar por `chars()` y no por bytes, con un test que use multibyte.
    - Anchors stale en implementation: `cross_session_all_threads` está en `:274`, no `:215`, y `cross_session_messages_for_thread` en `:289`, no `:230`.
    - `PanelHintFooter` se oculta en anchos chicos, y eso contradice el "SHALL show" de la spec.
    - La liveness está duplicada (el map `live` del backend y `liveSessionIdsAtom`) y las dos fuentes pueden discrepar.

En seguridad no encontré nada: no hay superficie nueva fuera de la app local y React escapa los previews. El rollback está limpio porque no hay schema change y el map por sesión no se persiste.

VERDICT: REVISE
