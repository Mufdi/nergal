# REVIEW

Pending (B5).

## Frontend review

Verificado: `npx tsc --noEmit` limpio y `pnpm test` verde (780 tests). Copy sin voseo. `role="status"`, listeners y atom correctos en lo esencial.

1. **important** `src/components/session/CodexHookNotice.tsx:11-18`. El fallo de `refreshAgents` solo va a `console.warn`. Escenario: el IPC falla, el botón vuelve a habilitarse y el usuario no ve nada. Fix: mostrar un toast de error (Sileo) o un `role="alert"` inline en el catch.
2. **important** `src/components/session/CodexHookNotice.tsx:28,40`. Colores fuera del sistema. `docs/design.md:27` define warning como yellow-500, y el aviso análogo (`src/components/settings/SettingsPanel.tsx:1006`) usa `border-yellow-500/30 bg-yellow-500/10 text-yellow-400`. `amber` está reservado a window chrome (`docs/design.md:565`). Fix: pasar a yellow, con texto `text-yellow-400`.
3. **important** `src/components/session/CodexHookNotice.tsx:38-46`. El botón es un `<button>` crudo, sin foco visible ni componente `Button`. Escenario: con teclado, Tab llega al botón sin indicador de foco. Fix: usar `Button` de `src/components/ui/button.tsx` (`variant="outline" size="xs"`) y añadir `focus:ring-1 focus:ring-inset focus:ring-primary`, porque `focus-visible` no dispara con foco programático en WebKitGTK.
4. **nit** `src/components/session/CodexHookNotice.tsx:15,44`. `refresh_agents` termina de inmediato: `request_refresh` corre en background (`src-tauri/src/hooks/server.rs:745`). Escenario: si el estado sigue `needs_attention`, el botón parpadea sin feedback. Fix: mantener `busy` hasta el siguiente evento `agents:hook-trust` (con timeout), o mostrar "Reescaneando…".
5. **nit** `src/components/session/CodexHookNotice.tsx:22`. El `role="status"` se monta ya poblado, y los lectores de pantalla pueden no anunciarlo. Fix: contenedor `role="status"` siempre montado con el contenido condicional dentro, o `role="alert"`.
6. **nit** `src/stores/agent.ts:112-116,128-130`. Si Codex llega sin `hook_status` (no instalado, o la caché aún vacía), el status previo `needs_attention` no se limpia. Escenario: se desinstala Codex, y el aviso persiste en una sesión Codex abierta. Fix: setear `null` cuando el entry de `codex` existe sin `hook_status`.
7. **nit** `src/stores/agent.ts:126-131`. El `.catch(() => {})` traga el error y la respuesta de `list_available_agents` puede pisar un evento `agents:hook-trust` más nuevo. Fix: loguear con `console.warn` y descartar la respuesta si ya llegó un evento.
8. **nit** `src/components/session/CodexHookNotice.tsx:28`. `rounded-md` en vez de `rounded-lg` (default de `docs/design.md:35`). Fix: `rounded-lg`.
9. **nit** `src/stores/codexHookNotice.test.ts` (tarea 8.1). Los tests cubren el atom y `refreshAgents`, pero ninguno renderiza el componente. Escenario: un cambio que rompa el click en Reescanear o la deshabilitación del botón no falla ningún test. Fix: un test con `@testing-library/react` que renderice el notice, haga click y compruebe `invoke("refresh_agents")` y `disabled`. Además, el atom se prueba solo vía `activeAgentMetadataAtom`; falta el camino `activeSessionAtom.agent_id` (`src/stores/agent.ts:55`).

Sin hallazgos: listeners (`src/stores/agent.ts:101-136`) se desuscriben en el cleanup de `src/App.tsx:211`, sin fugas ni doble listen bajo StrictMode. Re-render en `Workspace.tsx`: el atom derivado entrega un booleano y solo re-renderiza `CodexHookNotice`.

## Adversarial review

Alcance: `git diff main...HEAD` del código (Rust y TS). Verificado: `cargo test --lib hook_identity` verde (4 tests). Sin pánicos nuevos, sin `unwrap` fuera de tests. Identidad MCP y hook: el walk, el pin de start time y `resolve_caller` son correctos. Ningún camino de paste evita `ready_for_wake`. Los gates `cfg` compilan en `cargo check` para macOS y Windows.

1. **important** `src-tauri/src/pty.rs:265-268` (con `pty.rs:355-356`). El reader thread del PTY ahora toma el mutex global `instances` en cada reporte OSC 7501. Varios escritores retienen ese mutex durante un `write_all` bloqueante: `write_session_data` (`pty.rs:1959-1965`), `paste_to_session` (`pty.rs:2309-2312`). Antes el reader thread nunca tomaba ese mutex. Escenario: el usuario pega 200 KB en Claude Code a mitad de turno. `write_to_session_pty` corre en el main thread y retiene `instances` mientras escribe. El turno termina y Claude Code emite OSC 7501 `Done`. El reader thread se bloquea en `foreground_probe`. Claude Code sigue dibujando, llena el buffer de salida y se bloquea en su write síncrono a la TTY. Ya no lee stdin, así que el `write_all` nunca termina. Resultado: deadlock y la UI congelada, porque el main thread queda bloqueado. Fix: no tomar `instances` en el reader thread. Opciones: guardar en un `Arc` aparte un handle para `process_group_leader`, o usar `try_lock` y omitir el registro si falla. Además, llamar a `foreground_probe` solo cuando el cambio es `Working` a `Done`/`Idle`.

2. **nit** `src-tauri/src/hooks/server.rs:505-514`. `walk_peer` lee primero el foreground, que toma `session_ptys` e `instances`. Después lee los ancestros del peer. Si `instances` está retenido más de 250 ms, el CLI agota su espera y termina. `ancestors_of` devuelve vacío y el `Stop` se rechaza. Escenario: un paste grande en curso coincide con el `Stop` de otra sesión. El modo queda en `running` y la cola espera al siguiente turno. Fix: leer los ancestros y sus pgrps antes del probe del foreground, y usar `try_lock` en el probe.

3. **nit** `src-tauri/src/mcp/messaging.rs:143` y `:157`. `readiness_poll_with_outcomes` usa el `enabled` capturado al programar el poll. El poll puede durar sin límite mientras la sesión esté viva, idle y con cola. Escenario: el usuario apaga cross-session con un target en la shell. Luego relanza el agente y completa un turno. El poll ve el target listo y pega los mensajes pese al kill switch. Fix: leer `Config::load().cross_session.enabled` en cada iteración, o antes de `drain_idle`.

4. **nit** `src-tauri/src/mcp/messaging.rs:92`, `:485-492` y `:205`. El set de polls es por sesión e ignora si el poll lleva el gate de worktree. `ready_drain` y `send_to_session` programan polls sin gate. Si uno corre, el pedido con gate de `notify_outcome` o del `Stop` se descarta. Escenario: un outcome se retiene, y el agente consume sus mensajes con `read_messages`. El poll sin gate termina y el outcome espera al siguiente turno. Fix: pasar siempre el gate (`ctx.worktree_gate`, `try_state` en `ready_drain`), o registrar en el set una marca de "con outcomes".

5. **nit** `src-tauri/src/platform_proc.rs:723-728`. El test `without_proc_the_helpers_report_nothing` (`cfg(not(target_os = "linux"))`) llama a `ancestors_of`. El stub no Linux de `ancestors_of` se borró (evidence, grupo 6.3/6.4). Escenario: `cargo test` en macOS o Windows no compila. Los gates de CI solo corren `cargo check`, así que no lo detectan. Fix: quitar esa aserción del test, o restaurar un stub `cfg(test)`.

6. **nit** `src-tauri/src/mcp/delivery.rs:183-191` con `src-tauri/src/pty.rs:224-227`. macOS usa la rama de grupos de proceso: un valor ilegible retiene el paste. El design D7 dice otra cosa: "On non-Linux targets an unreadable value keeps today's behavior". Escenario: ninguno grave, porque macOS está congelado y la conducta es más segura. Fix: alinear el texto de D7 con el código (Linux y macOS retienen; Windows usa la marca).

Veredicto: un hallazgo important (deadlock por el mutex `instances` en el reader thread); conviene corregirlo antes del walk. El resto son nits.

## Security review

Alcance: `git diff main...HEAD` del código Rust, sin `docs/shortcuts.md`. Verificado: `cargo test --lib wake_ready` verde (2 tests). Sin hallazgos en estos puntos:

- `parse_proc_stat` parte del último `)`, así que un `comm` con `)` y espacios no desplaza campos.
- En Linux el hint de entorno ya no decide la identidad. Un hint que no coincide con el walk deja al caller sin identificar.
- `setpgid` solo une grupos de la misma sesión POSIX. Un proceso no puede saltar al árbol de otra sesión.
- El fd duplicado del master usa `F_DUPFD_CLOEXEC`, se crea tras el spawn y vive con el reader thread.
- Los bloques `unsafe` de `tcgetpgrp` y `tcgetattr` son sound.
- El texto relayed pasa por `sanitize_for_pty` y `strip_paste_markers`.
- El probe de Codex tiene timeout y single-flight, y no escribe config.

1. **important** `src-tauri/src/mcp/delivery.rs:172-191` (con `src-tauri/src/mcp/delivery.rs:118-136`). El gate compara solo el grupo de proceso y el modo del terminal. Un hijo del agente en el mismo grupo pasa el gate. Escenario: tras un turno, el usuario abre su prompt en `$EDITOR` con Ctrl+G de Claude Code. El editor hereda el grupo del agente y pone el terminal en raw. La sesión sigue idle. Otra sesión envía un mensaje. El wake se pega en el borrador del editor, seguido de `\r`. El texto relayed entra al prompt del usuario y se envía con su autoridad. Además el mensaje queda `delivered` y el agente nunca lo ve. No es una regresión, porque antes se pegaba sin gate. Pero D7 promete pegar solo en un agente listo. Fix: antes de pegar, revisar los descendientes del líder del grupo. Si alguno tiene `/proc/<pid>/fd/0` en el PTS de la sesión, la sesión no está lista. Hooks y servidores MCP usan pipes como stdin, así que no bloquean el wake.

2. **important** `src-tauri/src/hooks/server.rs:449-453` con `src-tauri/src/hooks/cli.rs:283` y `:296`. El ack no lleva veredicto. Un `PlanReview` rechazado por el binding deja al CLI bloqueado en el FIFO. Escenario: el usuario corre Claude Code dentro de `tmux` en una sesión Nergal. El servidor de tmux cuelga de init, el walk no encuentra la shell y rechaza el evento. El GUI sigue vivo y nunca registra el review. `ExitPlanMode` queda colgado hasta 30 minutos (`PLAN_REVIEW_WALL_CLOCK_SECS`) sin UI. Antes del cambio ese evento se procesaba. El design acepta romper `exec tmux`, pero no prevé este cuelgue. Fix: responder `ack` o `reject` según `event_is_bound`. En `plan_review`, ante `reject`, salir sin imprimir nada para que Claude Code use su prompt nativo.

3. **nit** `src-tauri/src/agents/state.rs:178-181` y `:280-292`. `TurnOwner::Group` guarda solo el pgid, sin el start time del líder. Solo se limpia con la entrada viva del PTY, no al salir el agente. Escenario: el agente sale y la shell sigue viva durante horas. Con cola pendiente, el readiness poll revisa cada 15 s. Un job nuevo en ese PTY reusa el pid del líder antiguo, por ejemplo `ssh` o `python` en raw. El gate pasa y el wake con `\r` se ejecuta en la shell remota o en el REPL. Requiere wraparound de pids (`pid_max` 4194304 en esta máquina), así que es improbable. Fix: guardar `(pgid, start_time_of(pgid))` y compararlo en `ready_for_wake`. Limpiar también el owner en un `SessionEnd` top-level.

4. **nit** `src-tauri/src/hooks/server.rs:376` y `:498-520`. El hook server no fija el start time del peer, a diferencia de MCP (`src-tauri/src/mcp/mod.rs:783`). Una conexión admite muchas líneas, y cada una vuelve a caminar el mismo pid. Escenario: un proceso del mismo uid, fuera de toda sesión, conecta, pasa el fd a un hijo y sale. Su pid se reusa dentro del árbol de la sesión B. El hijo envía un `Stop` falso para B y el binding lo acepta. Ese `Stop` marca idle y permite un wake a mitad de turno. Fix: leer `start_time_of(peer_pid)` al aceptar y rechazar la línea si cambió, como hace `ConnIdentity`.

5. **nit** `src-tauri/src/platform_proc.rs:568-570`. `read_proc_stat` usa `read_to_string`, pero `comm` admite bytes no UTF-8 (`prctl(PR_SET_NAME)`, un binario con nombre Latin-1). Escenario: un ancestro con ese nombre corta el walk y deja al caller sin identificar. Si es el propio peer, MCP falla en toda la conexión. Es fail-closed, pero rompe identidades legítimas. Fix: leer con `std::fs::read` y parsear bytes desde el último `)`.

6. **nit** `src-tauri/src/mcp/mod.rs:762-763`. En Linux, sin `peer_pid`, la identidad vuelve al hint cooperativo. Hoy no ocurre, porque tokio siempre da el pid de `SO_PEERCRED`. Aun así es un camino fail-open dentro de la rama Linux. Escenario: un cambio futuro en `peer_pid_of` devuelve `None` y reabre la suplantación vía `NERGAL_SESSION_ID`. Fix: en Linux, devolver `None` cuando falta el pid.

7. **nit** `src-tauri/src/agents/codex/hook_trust.rs:130-142`. `child.kill()` mata solo al hijo directo, y el hijo hereda el cwd de Nergal. El `codex` de npm es un wrapper de Node que lanza el binario nativo. Escenario: el app-server nativo se cuelga y el timeout mata solo a Node. El nativo queda huérfano y el thread lector de stdout sigue bloqueado. Cada Rescan repite la fuga. Fix: lanzar con `process_group(0)` y matar con `kill(-pgid, SIGKILL)`. Fijar `current_dir(home)` para alinear el proceso con `cwds`.

Veredicto: dos hallazgos important (wake pegado en un editor hijo del agente, y `PlanReview` rechazado que cuelga `ExitPlanMode`); conviene corregirlos antes del walk. El resto son nits.
