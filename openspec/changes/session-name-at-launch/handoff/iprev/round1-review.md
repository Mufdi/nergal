## Review: `session-name-at-launch` (FRI-642)

Verifiqué las afirmaciones del plan contra el código. Los símbolos, las líneas y el conteo de 16 sitios `SpawnContext {` son correctos. Hay dos cosas comprobadas también con los binarios locales:

- **Claude Code**: `claude --help` en 2.1.334 muestra `-n, --name <name>`.
- **Codex**: el binario instalado es 0.173.0 y contiene el slash command "rename the current thread". También contiene el string `' is disabled while a task is in progress.`, que importa para el hallazgo 3.

### Hallazgos

1. **[high] El paste del rename en `Stop` choca con los drains existentes e ignora el predicado de "seguro pegar" que ya existe.**
   - Artefactos: design §3 ("Where Stop is handled… next to the cross-session drain") e implementation.md § "`Stop` handling".
   - Código: `hooks/server.rs:1537-1541` documenta un invariante explícito: como máximo un paste por transición a idle, porque dos pastes seguidos se pisan el `\r` del submit. El drain cross-session (`server.rs:1542`) y el de worktree outcomes (`server.rs:1546-1549`) lo respetan. El plan agrega un tercer paste en el mismo `Stop` sin fijar el orden ni condicionarlo a `delivered == 0`.
   - Tampoco reutiliza `AppBridge::ready_for_wake` (`mcp/delivery.rs:118-136`: foreground probe, turn owner, `delivery_busy`, `terminal_clear_of_foreign_readers`), ni `stop_drain_allowed` (`server.rs:1528`), ni el marcador in-flight (`delivery.rs:327`).
   - Escenario realista: una worker session de Codex creada por `create_worktree_session` (fresh launch, por lo tanto armada) con un mensaje pendiente en su primer `Stop`. Resultado: `/rename x` y la wake note se mezclan y se envía un prompt corrupto. El poll asíncrono `schedule_readiness_poll_for_app` (`server.rs:1544`) también puede pegar dentro de la ventana de 250 ms del rename.
   - Fix: correr el rename después de los dos drains, solo si `delivered == 0` y si `ready_for_wake(csid)` es true. Compartir el in-flight marker o, si no, documentar la exclusión.

2. **[high] Race entre `take_rename_on_stop` y el `\r` diferido: tipeo del usuario en la ventana de settle.**
   - Artefactos: implementation.md (gate consumido al devolver true) y design §3 ("reuses `paste_and_submit_settled`").
   - Código: `pty.rs:2684-2703` pega y 250 ms después escribe `\r` sin volver a mirar nada. Como el gate ya se quitó del mapa, un `Edit` en esa ventana no se registra.
   - Si el usuario empieza a escribir justo cuando termina la respuesta:
     - Teclas antes del paste: `abc/rename x`, que se envía al modelo como prompt.
     - Teclas después del paste: el thread queda renombrado como `x` más el texto del usuario, y ese texto se pierde.
   - Es justo la corrupción del draft que el guard quiere evitar. Linear y ClickUp usan este path de forma segura porque ahí el usuario es quien dispara la acción y no está escribiendo; aquí el envío no lo pidió el usuario.
   - Fix: un sender propio con estado `Sending` en el gate. Si llega un `Edit` entre el paste y el submit, se omite el `\r`. El usuario ve `/rename x…` en el input box en lugar de un submit automático de texto mezclado. Requiere un test con el harness de captura.

3. **[medium] El gate se consume antes de saber si Codex aceptó el `/rename`; un rechazo nunca se reintenta.**
   - Artefactos: design § "Risks" (solo cubre Esc y el paste de slash commands) y spec "Sent at most once".
   - El hook `Stop` de Codex corre dentro del ciclo de vida del turno. Además, un follow-up encolado arranca el turno siguiente apenas termina el primero. En ambos casos el `/rename` + Enter puede llegar con una task corriendo, y Codex 0.173 tiene el rechazo `' is disabled while a task is in progress.`.
   - El rename se pierde en silencio y el texto puede quedar en el input box.
   - Fix mínimo: la verificación de readiness del hallazgo 1, más un caso en el walk 6.6 con un follow-up encolado (Tab) durante el primer turno.

4. **[medium] La lista de choke points de input está incompleta.**
   - Artefactos: implementation.md, "Input choke points in `pty.rs`" y "Wiring".
   - `terminal_scroll` en alt screen sin mouse mode convierte la rueda del mouse en flechas (`pty.rs:2821-2825`, `terminal/session.rs:689-720`). En el input box vacío de Codex, Up recupera el prompt anterior del historial mientras el gate sigue diciendo `draft_clean`. En el `Stop` siguiente, `/rename x` se pega sobre ese prompt recuperado y se envía.
   - `terminal_mouse_button` (`pty.rs:2854`) tampoco está clasificado.
   - Fix: `note_input(Edit)` cuando `mouse_wheel` o `mouse_button` escriben al PTY, o al menos en el branch de alt screen de `terminal_scroll`.

5. **[medium] "La última tecla fue Enter" no significa "draft vacío" cuando Enter acepta un popup.**
   - Artefacto: design §3, "Classifying input".
   - En Codex, Enter con el popup de `@` (mención de archivo) o de slash commands abierto completa la selección; no envía nada.
   - Ejemplo: el usuario escribe `mira @src/ma` durante el turno y acepta con Enter. El draft sigue lleno pero el gate lo marca limpio, así que en el `Stop` se pega el rename sobre ese texto y se envía.
   - La sección Risks cubre Tab y Up pero no este caso. Como mínimo debe quedar documentado como límite aceptado y entrar al walk.

6. **[medium] El quoter basado en lista negra no cumple el SHALL de la spec ("quote the name so the shell passes it as one literal argument").**
   - Artefactos: `specs/cc-adapter/spec.md` líneas 7 y 51-55; design §2.
   - Código: `pty.rs:1119-1131`. Aun con `* ? [ ] ~ # { } !` agregados:
     - zsh tiene `EQUALS` activo por defecto: un nombre que empieza con `=` (`=foo`, `==== wip`), como palabra suelta con dos args, se expande a la ruta del comando o falla con "foo not found". El `cd … &&` aborta el launch.
     - Con `EXTENDED_GLOB`, `^` es un operador de glob (`fix^bug` da "no matches found").
   - Fix de fondo: invertir `posix_maybe_quote` a lista blanca. Solo pasa sin comillas si todos los caracteres están en `[A-Za-z0-9_./:@%+,=-]` y el primero no es `=` ni `~`. Los args actuales (`--resume`, UUIDs, `--permission-mode`, `workspace-write`) siguen sin comillas, así que no hay churn en los tests.

7. **[medium] Nota del revisor: `--name <name>` en dos args en vez de un solo `--name=<name>`.**
   - Artefactos: design §1 "Alternatives" (lo rechaza por la decisión del usuario), `interview_answers.cc_name_flag`, tasks 2.1 y 2.2, escenarios de la spec.
   - Evidencia empírica: en 2.1.334, `claude --name --version` tomó `--version` como valor del nombre y cayó a modo print. O sea, la opción con valor requerido consume el siguiente argv sin condición, y `--name -x` hoy no se malinterpreta como flag. El caso del guion inicial no es un bug actual.
   - Pero el plan:
     - (a) depende de un detalle del parser de CC que ningún test fija; solo lo verifica el walk 6.5.
     - (b) deja el nombre crudo al inicio de una palabra, lo que dispara el bug de zsh `=` del hallazgo 6.
   - `--name=<name>` resuelve los dos problemas con un cambio de una línea. Su único costo es actualizar los escenarios (`["--name=fix login"]`, `["--resume", "aaaa-1111", "--name=renamed"]`).
   - Como contradice una decisión ya tomada, el plan debe presentarle esta evidencia al usuario y pedir su confirmación explícita. No debe cerrar el tema con "a leading `-` is a manual walk check".

8. **[medium] Cobertura de tests: el cableado de los choke points no se prueba.**
   - Artefacto: tasks 4.1.
   - Solo se prueba `note_input` y `take_rename_on_stop` directamente. Si falta la llamada en `paste_to_session`, `submit_to_session` o `write_session_data`, todos los tests igual pasan.
   - Ya existe un harness con writer capturado (`pty_deliver_prompt_tests.rs:28-65`, `register`): `deliver_prompt` debería dejar el draft limpio, `paste_to_session(.., false)` sucio y `write_session_data("x")` sucio.
   - Escenarios de la spec sin test:
     - "A relaunch of the same session re-arms": la limpieza en `kill_session_pty_inner` no se prueba.
     - El orden respecto de los drains (hallazgo 1).
     - La cancelación del submit (hallazgo 2).
   - "Untrusted hooks give no rename" no es testeable y debería declararse como solo de walk.

9. **[low] `turn_completed` se escribe y nunca se lee.**
   - Artefactos: implementation.md § "Rename gate" (`on_stop` devuelve `draft_clean`) frente a design §3 (`armed, turn_completed, draft_clean`).
   - En el build sin tests, rustc lanza el warning "field is never read", y `cargo clippy -- -D warnings` (task 6.1) falla.
   - Además, design e implementation no coinciden en los campos (`armed` sí o no). Conviene unificarlos y eliminar el campo muerto.

10. **[low] El rename manual del sidebar no desarma el gate.**
    - Código: `Sidebar.tsx:253-260` escribe `/rename <name>\r`, que se clasifica como `Submit`. El gate sigue armado y en el primer `Stop` pega un `/rename` duplicado.
    - Con el mismo nombre es inocuo, pero expone sin necesidad las races de los hallazgos 1 y 2.
    - Fix: que el comando `rename_session` (`commands/workspaces_sessions.rs:755`, en backend) quite la entrada del gate. Así el flujo manual del frontend no cambia, como pide la decisión del usuario.

11. **[low] Un `Stop` tardío del launch anterior puede disparar el gate del relaunch.**
    - Si el usuario mata y relanza rápido una sesión de Codex, el `Stop` del proceso viejo puede llegar después de que el gate nuevo quedó armado. Así el rename se pega antes del primer turno del launch nuevo, lo que viola el invariante de la spec.
    - Fix: guardar el `pty_id` en el gate y compararlo con `agent_state.live_pty(csid)` al recibir el `Stop`.

### Resumen

El lado de Claude Code está bien planteado. Le faltan el quoting por lista blanca (hallazgo 6) y una decisión explícita sobre `--name=` (hallazgo 7). El lado de Codex tiene dos problemas de integridad del input del PTY:

- No se coordina con los pastes que ya existen en `Stop` ni con el predicado de readiness.
- Tiene una race durante el settle que puede enviar el texto del usuario mezclado con el rename.

A eso se suman choke points de input que faltan (scroll y mouse) y tests que no cubren el cableado.

VERDICT: REVISE
