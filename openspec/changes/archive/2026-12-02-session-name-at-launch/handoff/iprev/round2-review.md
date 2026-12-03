Round 2 de la revisión de `session-name-at-launch`: el plan corrige la mayoría de lo que marcó la round 1, pero quedan dos problemas graves en el lado de Codex. Uno está confirmado en el código; el otro es un supuesto sin evidencia sobre cómo Codex recibe el write.

### Estado de los hallazgos de la round 1

| # | Estado |
|---|---|
| 1 drains / one-write-per-idle | Parcial. Ver hallazgo 1 nuevo: falta el in-flight marker y el paste del worktree drain. |
| 2 race del settle | Corregido con un solo write. A cambio aparecen el hallazgo 2 (paste-burst) y el 4 (TOCTOU). |
| 3 rechazo de Codex con una task en curso | No corregido. La mitigación que cita el plan no funciona (hallazgo 3). |
| 4 choke points de input | Corregido. Queda demasiado amplio para mouse (hallazgo 6). |
| 5 Enter que acepta un popup | Documentado como límite aceptado, con paso en el walk. OK. |
| 6 whitelist del quoter | Corregido. `""` cumple la whitelist por vacuidad; task 3.1 lo fija. OK. |
| 7 `--name=` | Corregido en design, tasks y spec. Queda texto viejo en el proposal (hallazgo 7). |
| 8 cobertura de tests | Parcial. Varios tests no se pueden correr tal como están escritos (hallazgo 5). |
| 9 `turn_completed` | Eliminado. OK. |
| 10 desarmar con el rename manual | Corregido. OK. |
| 11 `Stop` tardío del launch anterior | Corregido con `pty_id` contra `live_pty` (`agents/state.rs:317`, `:332`). OK. |

### Hallazgos

1. **[high] El rename puede ser un segundo write en el mismo `Stop` y pisar el `\r` pendiente de otro paste.**
   - Artefactos: design §3 "Sending", puntos 1-3 y "needs no in-flight marker"; implementation § "`Stop` handling"; spec "Deferred when a drain delivered a message".
   - `drain_worktree_outcomes` (`mcp/worktree_sessions.rs:569-597`) corre cuando `delivered == 0`, devuelve `()` y puede pegar con `wake_idle`. Eso deja el in-flight marker puesto y un `\r` diferido 250 ms (`mcp/delivery.rs:100-110`). El rename corre después con `delivered == 0` y `ready_for_wake == true`, y escribe en ese mismo `Stop`.
   - `drain_idle` también devuelve 0 cuando `try_mark_in_flight` falla (`delivery.rs:327`), o sea cuando una wake anterior todavía espera su submit.
   - `ready_for_wake` (`delivery.rs:118-136`) no mira el in-flight set.
   - Resultado: `<nota pegada>/rename x\r` se envía como un solo prompt corrupto, y el `\r` diferido cae en vacío. Es la misma clase de bug que el invariante de `server.rs:1537-1541` busca evitar.
   - El caso realista es una worker session de Codex creada por `create_worktree_session` que recibe un outcome en su primer `Stop`.
   - Fix:
     - `drain_worktree_outcomes` devuelve si pegó, y el rename se omite en ese caso.
     - El sender toma `try_mark_in_flight(csid)` antes de escribir: si falla, difiere; después del write llama a `clear_in_flight`.
     - Agregar un test para "outcome pegado en este `Stop` → no hay rename" y otro para "in-flight tomado → no hay rename".

2. **[high, sin verificar] El write crudo único puede no enviarse en Codex por el paste-burst.**
   - Artefactos: design §3 "Sending" y Risks ("the rename path is already proven for Codex"); `interview_answers.codex_rename_send`.
   - El binario instalado (codex-cli 0.173.0) contiene `tui/src/bottom_pane/paste_burst.rs` y la opción `disable_paste_burst`. Entiendo que en el upstream de codex-rs un Enter que llega dentro de una ráfaga rápida de caracteres sin bracketed paste, o justo después, se inserta como newline en lugar de enviar. Eso no lo pude confirmar en el binario.
   - `/rename fix login\r` en un solo `write_all` llega en un solo read. Así que puede quedar `/rename fix login⏎` en el composer y el gate ya se habrá quitado, porque el write terminó bien. El próximo prompt del usuario sale con ese texto adelante: input equivocado en el PTY.
   - El repo ya documenta una race análoga con bracketed paste en `pty.rs:2654-2657`.
   - Ningún artefacto cita evidencia de que el rename del sidebar (`Sidebar.tsx:259`) funcione en Codex 0.173.
   - Esta decisión es del usuario, así que no la reabro. Pero el plan debe verificarla antes del build: rename manual desde el sidebar en una sesión Codex 0.173 inactiva, revisando que el título cambie y que el composer quede vacío.
   - Si falla, hay que volver a llevar la decisión al usuario. La alternativa sería texto + `\r` después de un settle, cancelando el `\r` si llega un `Edit` en el medio.

3. **[medium] `ready_for_wake` no ve el estado interno de Codex en el `Stop`, así que la mitigación del rechazo "disabled while a task is in progress" no funciona.**
   - Artefactos: design §3 punto 3 ("a queued follow-up that starts the next turn fails this check") e implementation § "Per-phase risk".
   - El propio `Stop` pone el modo en `idle` (`hooks/server.rs:1486`) y registra el turn owner (`server.rs:585-613`, `:787`) antes del drain block. Por eso `delivery_busy` es false y `wake_ready` es true justo ahí.
   - El hook recibe el ack antes de que corra el handler (`server.rs:445-449`), y desde ese momento Codex termina su turno, o arranca el follow-up encolado, en paralelo con el write de Nergal.
   - El string `' is disabled while a task is in progress.` está en el binario. Si Codex rechaza el comando, el gate ya se quitó porque el write terminó bien, y el rename se pierde en silencio.
   - Fix mínimo:
     - Corregir el texto de design y del risk table: `ready_for_wake` no cubre esto.
     - Escribir después de un settle corto, re-chequeando bajo lock el gate y `delivery_busy`. Así un `UserPromptSubmit` del follow-up encolado alcanza a marcar busy.
     - Otra opción: quitar el gate solo cuando se confirme el rename (Nergal ya hace tail del rollout de Codex en `codex/rollout_tail.rs`).
     - El walk 6.7 debe registrar si el rename llegó.

4. **[medium] TOCTOU entre `check` y el write: el gate no está bajo lock y en el medio hay una lectura de DB.**
   - Artefactos: implementation § "`Stop` handling" (orden: `rename_gate_ready`, leer el nombre de DB, `write_session_data`, quitar el gate).
   - Entre `check` y el write se toma `db.lock()`, que puede esperar. Un keystroke que llega en esa ventana pasa por `note_input(Edit)` y se escribe al PTY antes del rename. Resultado: `a/rename x\r` sale como prompt. Es una versión acotada del hallazgo 2 de la round 1.
   - Fix:
     - Leer el nombre primero.
     - Después tomar el lock de `rename_gates`, hacer `check`, escribir y quitar la entrada, todo bajo ese lock. Así `note_input` de `terminal_input` (llamado antes del write, `pty.rs:2710+`) se serializa contra el rename.
     - Ojo: con el lock tomado no se puede llamar a `write_session_data`, porque llama a `note_input` y `std::Mutex` no es reentrante (deadlock). Hace falta un write crudo vía `writer_for`.
     - Documentar el orden de locks (`rename_gates` antes de `session_ptys`/writer) y no tomar `rename_gates` con `session_ptys` tomado en `kill_session_pty_inner` (`pty.rs:2419-2431`).

5. **[medium] Varios tests de tasks 4.2, 4.6 y 5.2 no se pueden correr tal como están escritos.**
   - El crate no tiene `tauri::test`: `Cargo.toml:10` sin features; lo confirman `hooks/server.rs:2360` y `commands/plans.rs:227`.
   - Sin eso no se pueden invocar `terminal_scroll` (`pty.rs:2801`), `terminal_mouse_button` (`:2854`), `terminal_input` (`:2710`, pide `AppHandle`), `terminal_paste` (`:2500`) ni `rename_session` desde un test.
   - Además, el `TerminalSession` del harness escribe a `std::io::sink()` (`pty_deliver_prompt_tests.rs:45`).
   - `maybe_send_launch_rename(app, …)` recibe `AppHandle`, así que 5.2 tampoco corre.
   - El wiring de `terminal_input` y `terminal_paste` no tiene ningún test.
   - Fix: especificar funciones `*_inner(&PtyManager, …)` para los choke points y para `rename_session`, y un sender que reciba `&PtyManager`, `&dyn SessionDelivery` y el nombre.

6. **[low] `terminal_mouse_button` marca `Edit` aunque no se escriba nada.**
   - Artefacto: design §3 "Classifying input".
   - Si la app no tiene mouse reporting, wezterm no escribe nada. Aun así, cada click para enfocar o seleccionar texto (y cada `move` con botón apretado en alt screen, `terminalService.ts:1054-1055`) ensucia el draft y difiere el rename.
   - Clasificar `Edit` solo en `press`, o solo cuando el mouse reporting está activo.

7. **[low] El texto del proposal no coincide con lo decidido.**
   - `proposal.md:28` todavía dice "`--name <session name>`" (forma de dos args).
   - `proposal.md:5` y design §Context dicen Codex 0.172, pero el instalado es 0.173.0.

8. **[low] Un claim falso en design.**
   - Design §3 dice que el readiness poll "sees the busy state". El write del rename no cambia ningún estado busy.
   - En la práctica no tiene consecuencias, porque `/rename` se procesa al instante y no abre turno. Igual hay que corregir el texto.

VERDICT: REVISE
