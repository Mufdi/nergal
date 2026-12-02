La round 3 todavía no queda aprobada. Ningún hallazgo es crítico ni alto, pero quedan dos medios en el lado de Codex, y ambos pueden terminar en input equivocado en el PTY o en build desperdiciado.

### Estado de los hallazgos de la round 2

| # | Estado |
|---|---|
| 1 Segundo paste en el mismo `Stop` | Corregido. `drain_launch_rename` corre después de `drain_idle` y `drain_worktree_outcomes` y toma el mismo `try_mark_in_flight` (`mcp/delivery.rs:287`, `mcp/worktree_sessions.rs:577`). Si cualquiera de los dos pegó, el marker sigue tomado y el rename se difiere. Lo cubre el test con marker tomado de la task 4.1. |
| 2 Paste-burst con un write crudo | Corregido en lo mecánico: ahora va por `wake_idle`, con bracketed paste y `\r` después de 250 ms (`delivery.rs:98-110`), así que el paste-burst ya no aplica. Sigue sin verificar que Codex acepte un `/rename` pegado (ver hallazgo 2). |
| 3 Rechazo "disabled while a task is in progress" | Texto corregido. Queda como límite aceptado en Risks y en el walk 7.7. OK. |
| 4 TOCTOU | Documentado como ventana residual, igual que el cross-session wake. Es coherente con la decisión del usuario `codex_rename_send`. OK. |
| 5 Tests que no corrían | Corregido con seams `*_inner`, `MockDelivery` y el harness con writer capturado. Revisé que `kill_session_pty_inner` ya se testea así (`pty_liveness_tests.rs:73`) y que `AgentRuntimeState::bootstrap()` sirve en tests. |
| 6 Mouse | Corregido: solo `press` con reporting activo. |
| 7 Texto del proposal | Parcial (hallazgo 5). |
| 8 Claim falso sobre el readiness poll | Corregido (Revision 1, "Corrected claims"). |

### Hallazgos

1. **[medium] Un Enter que responde un approval de Codex marca el draft limpio aunque el composer conserve texto. El rename se pega detrás de ese texto y sale como prompt al modelo.**
   - Artefactos: design §3 "Classifying input" (Enter suelto = `Submit`), Risks (solo lista el Enter que acepta un popup de completion), spec codex-adapter "Draft state follows the last input".
   - Cómo pasa:
     - Durante el primer turno el usuario escribe `abc` en el composer.
     - Aparece un overlay de approval y lo acepta con Enter.
     - `terminal_input` (`pty.rs:2710`) lo clasifica como `Submit`, pero ese Enter lo consumió el overlay, no el composer.
     - En el `Stop`, `draft_clean` es true. `wake_idle` pega `/rename fix login` y el submit envía `abc/rename fix login` como turno nuevo.
   - Es input equivocado en el PTY más un turno no pedido. El caso es realista con la política de approval `on-request` de Codex y con escribir por adelantado (Codex permite encolar).
   - Es pariente del límite del popup, que el usuario aceptó, pero no aparece en Risks ni en el walk.
   - Codex no instala un hook de permisos (`agents/codex/setup.rs:96-103` no tiene `PermissionRequest`), así que el modo `needs_attention` de los hooks no sirve como señal.
   - Fix: si Codex reporta root `Blocked` por OSC 7501 mientras hay un approval abierto, clasificar ese Enter como `Ignore`, que conserva el estado anterior. Si no hay señal, agregarlo a Risks como límite aceptado y sumar un paso de walk: escribir `abc`, aprobar con Enter y verificar qué se envía.

2. **[medium] El supuesto que sostiene toda la mitad Codex (que un `/rename <name>` pegado se ejecute como slash command) sigue sin verificar, y la verificación quedó para después del build.**
   - Artefactos: Risks ("Codex may treat the pasted `/rename x` differently…"), walk 7.6.
   - La round 2 pidió verificarlo antes del build. El plan lo dejó en el walk, con "decisión del usuario si falla".
   - Si falla, se pierde todo el trabajo de las tasks 1, 4, 5 y 6.
   - Verificarlo hoy es barato y no requiere código:
     - En una sesión Codex 0.173 inactiva, copiar `/rename prueba` al portapapeles.
     - Pegarlo con el paste de la terminal (`terminal_paste` usa bracketed paste cuando el TUI activó DECSET 2004, `pty.rs:2522-2525`), esperar y apretar Enter.
     - Confirmar que el título cambia y que el composer queda vacío.
   - Fix: agregar una task 0 (spike manual) que bloquee las tasks 1, 4, 5 y 6.

3. **[low] El chequeo de "`Stop` tardío de un PTY anterior" no distingue de qué PTY viene el `Stop`, así que la protección que describen design y spec casi no actúa.**
   - Artefactos: design §3 (`note_stop(live_pty)`), spec "A late Stop of the previous launch is ignored", task 1.1.
   - `note_launch_stop` compara la entrada armada con `agents.live_pty(sid)`, que es el PTY actual de la sesión (`agents/state.rs:317`), no el PTY que emitió el `Stop`.
   - `mark_live(p2)` corre en `reserve_session_pty`, antes del spawn, y el arm corre después de `send_launch`. Por eso cualquier `Stop` procesado después del arm ve `live == p2`, venga de donde venga.
   - La protección real es otra: el disarm en `kill_session_pty_inner`, más la ventana de más de 200 ms entre kill y arm (`pty.rs:1659-1662`).
   - No es explotable en uso realista, pero el texto y el escenario del spec sobrevenden la garantía.
   - Fix: corregir el texto, o atar el `Stop` al PTY comparando el shell pid del peer walk del hook con `agents.shell_pid(sid)`.

4. **[low] El orden "clear marker → disarm" de `on_settled` deja una ventana mínima para un rename duplicado.**
   - Artefactos: design §3 paso 6, implementation § "State and delivery".
   - Entre `clear_in_flight` y `disarm`, otro drain con la entrada todavía elegible puede volver a pegar.
   - En el caso confirmado, hacer `disarm` antes de `clear_in_flight` es igual de seguro contra fugas, porque `disarm` es un `DashMap::remove` que no falla.

5. **[low] `proposal.md:38` sigue con la forma de dos args: "gains `--name <session name>`".**
   - Contradice `interview_answers.cc_name_flag` y el spec. Es el hallazgo 7 de la round 2, todavía abierto.

6. **[low] Falta un test de `resume_pick` con nombre.**
   - Con `ctx.resume_from == "resume_pick"` los args quedan `["--resume", "--name=x"]`.
   - El parseo depende de que el `--resume [value]` opcional de Claude Code no consuma un argv que empieza con `-`. El design mismo documenta que `--name` sí consume el siguiente argv sin condición.
   - Fix: agregar el caso a la task 2.2 y un paso de walk (resume picker con nombre).

7. **[low] El design no nombra el accessor de mouse reporting, que ya existe.**
   - El accessor es `terminal.is_mouse_grabbed()` (`terminal/session.rs:884`). El design deja abierto "if the session type has no accessor… press only".
   - Fix: fijarlo en implementation.md y exponerlo como `pub fn` en `TerminalSession`. El test de la task 5.2 puede activar reporting con `advance_bytes(b"\x1b[?1000h")`.

8. **[low] Detalles menores:**
   - implementation cita `pty.rs:1633` como el local `pty_id`, pero ese local se define en `pty.rs:1583`. 1633 es solo el argumento de `spawn_pty`.
   - `openspec validate` advierte que el texto del requirement de codex-adapter pasa de 500 caracteres.
   - La regla de la whitelist en design §2 no menciona el string vacío: `all()` es vacuamente true y el arg desaparecería. Lo fija la task 3.1, pero la regla escrita debería decirlo.

### Verificado sin hallazgo

- Los 16 sitios de `SpawnContext {`.
- `cc_resume_args` (`claude_code/adapter.rs:96-102`).
- El bloque de drains del `Stop` (`hooks/server.rs:1525-1551`).
- `wake_idle` pega la nota tal cual y hace el submit separado (`delivery.rs:92-113`).
- `ready_for_wake` no lee el in-flight set.
- Los puntos de entrada de input están completos: las rutas de ClickUp y Linear pasan por `paste_to_session` o `paste_and_submit_settled`; el IME usa `code: "IME"` y queda como `Edit`; `terminal_focus` no toca el draft.
- Con la whitelist, ningún arg de adapter depende de una expansión de shell (sin `~` ni `$`).
- `should_arm_rename` cubre el modo `"continue"` del frontend (`terminalService.ts:418`).

VERDICT: REVISE
