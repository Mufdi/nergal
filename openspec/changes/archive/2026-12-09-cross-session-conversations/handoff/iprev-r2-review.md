Revisé la ronda 2 en modo read-only. Casi todo lo de la ronda 1 quedó resuelto: los puntos 1, 4, 6–10 y 12–14 están cerrados. Los puntos 2, 3, 5 y 11 quedaron a medias, y aparecieron regresiones nuevas.

1. **High: la emisión de `session:liveness` no cubre las muertes normales.** Afecta a design D3, implementation Plan §2b y la sección "Verified codebase facts".
   - Las tres líneas citadas son reserve (`pty.rs:1551`), rollback (`:1569`) y spawn abortado (`:1822`).
   - El EOF del agente muere por `on_agent_pty_eof` → `mark_dead_if_notes` (`pty.rs:1436,1675`).
   - El kill de una sesión muere por `kill_session_pty_inner` (`pty.rs:2628`). Ninguno de los dos emitiría el evento.
   - Además, `reserve_session_pty` (`pty.rs:1540`) no recibe `AppHandle` y emitiría con el lock de `session_ptys` tomado.
   - Fix: un helper que emita después de cada mutación de `live_ptys`, en los cinco call sites.

2. **Medium: hay un segundo emisor de `crossmsg:new` sin `participants`.** Afecta a Plan §2 y la tarea 1.3.
   - `src-tauri/src/mcp/worktree_sessions.rs:858` emite `thread_id/to/from` y nadie lo actualiza.
   - `CrossSessionSend` (`db/cross_session.rs:384`) no devuelve participants, así que hace falta leer el thread después del commit.

3. **Medium: el plan no dice si `crossSessionThreadsAtom` se sigue cargando.**
   - `SessionRow.tsx:130` usa `crossSessionActiveParticipantsAtom`, que se deriva de ese atom (`crossSession.ts:50-56`).
   - Si el loader de threads se reemplaza, el indicador del sidebar queda vacío.
   - Fix: derivarlo de las conversaciones o mantener el loader, y testearlo.

4. **Medium: el anclaje de scroll no se resetea al cambiar de conversación sin remount.** Afecta a D4 y la tarea 4.1.
   - Al cambiar de sesión, el mismo detail recibe otra key.
   - `shouldStickToBottom` mediría el scroll de la conversación anterior, y la nueva abriría a mitad.
   - Fix: un cambio de key fuerza scroll al fondo, con un test para ese caso.

5. **Low: `G` con una sesión completed no cambia la sesión activa.**
   - `useOpenSession` abre un tab de transcript y retorna (`useSidebarController.ts:56-59`).
   - El escenario "G jumps to the other side" exige que `B` pase a ser la activa. Hay que alinear el escenario.
   - Tampoco está definido qué pasa si el participante no existe en `workspacesAtom`.

6. **Low: `goToTarget` no tiene fallback en 3+ participantes.** D5 elige al autor más nuevo "among the others". Si solo escribió la sesión activa, no hay target. Fix: usar el primer otro participante.

7. **Low: el mark-seen de la conversación no emite `crossmsg:human-seen`.** `cross_session_mark_seen` sí lo emite (`messaging.rs:853`). El plan no lo pide para `cross_session_mark_conversation_seen`.

8. **Low: el cursor de la lista se restaura por thread id.** `lastThreadRef` y `data-thread-id` (`CrossSessionPanel.tsx:115-121`) deben pasar a usar la key. El Plan §5 no lo menciona.

9. **Low: quedaron textos viejos que contradicen la revisión (resto del punto 11 de la ronda 1).**
   - Design Risks todavía dice "session start/end events" y "This change only ADDS requirements".
   - El mermaid todavía dice "session events".
   - Proposal todavía dice "Existing requirements are not rewritten", pero ahora hay un MODIFIED.

10. **Low: el requirement MODIFIED mezcla la terminología vieja.**
    - El título y los escenarios siguen diciendo "open thread" y "thread T1/T2".
    - Hay un typo: "an newer fetch".
    - Con el contrato de key, los escenarios deberían hablar de conversaciones.

11. **Low: el test de la tarea 1.4 es vago.** "Pure helper or harness" no exige cubrir EOF ni kill. Debe nombrar las cinco transiciones de liveness.

En seguridad no encontré nada nuevo. El rollback sigue limpio: los comandos son aditivos, el payload solo crece y no hay schema change.

VERDICT: REVISE
