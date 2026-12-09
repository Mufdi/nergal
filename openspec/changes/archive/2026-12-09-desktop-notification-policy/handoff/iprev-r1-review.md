## Revisión de `desktop-notification-policy` (FRI-672)

1. **high**: D3 y el requirement de `idle_prompt` no pueden funcionar tal como están (design.md D3, spec "A turn end notifies only when…"). El hook `Notification` instalado filtra con `permission_prompt|agent_needs_input|agent_completed` (`src-tauri/src/setup.rs:60`, `openspec/specs/cc-adapter/spec.md:156`). `idle_prompt` nunca llega a Nergal, así que el mapeo del paso 3 en implementation.md queda como código muerto. Hay dos salidas: agregar `idle_prompt` al matcher, con su resync y test del HOOKS row, o eliminar D3.

2. **high**: con una tarea de fondo que no termina, la sesión deja de notificar el idle (spec "Stop with background work stays silent"). `background_tasks` incluye shells en background (`summarizeItems` usa `command`, `src/stores/hooks.ts:179`). Un `pnpm dev` en background deja todo `Stop` en silencio. Como el punto 1 deja sin `idle_prompt` de respaldo, ese idle no se notifica nunca. El plan tiene que definir qué entradas cuentan como pendientes (agents o shells) y cubrirlo con un test.

3. **medium**: "Modified Capabilities: None" es falso (proposal.md § Capabilities). Estos escenarios exigen notificar sin condición: `linear-mirror/spec.md:215`, `clickup-mirror/spec.md:142`, `platform-desktop-integration/spec.md:90,95` y `activity-timeline/spec.md:149`. Faltan los deltas MODIFIED. Sin ellos, al archivar quedan specs que se contradicen.

4. **medium**: con nivel `all`, una notificación `info` consume la ventana y bloquea el `idle` real (spec "Per-session limit"). Ejemplo: "Task completed" a las 10:00 suprime el idle de las 10:02. El riesgo de design.md solo cubre el nivel por defecto. Conviene darle prioridad a `idle` o separar las ventanas, y agregar un test.

5. **medium**: el setting tiene dos fuentes de verdad (implementation.md paso 6, spec "Change the level"). SettingsPanel muta `configAtom` en vivo y persiste recién al apretar Save (`SettingsPanel.tsx:3294,3306`). El frontend aplica el nivel sin guardar, mientras el backend lee el disco (`Config::load`). Si se cierra sin Save, Linear/ClickUp y los hooks divergen. La spec dice "Changing it SHALL save", así que hay que guardar en `onValueChange`.

6. **medium**: el kind `attention` es demasiado amplio (implementation.md paso 3). Todo `notification_type` distinto de `idle_prompt` pasa a `attention`, aunque CC también emite tipos informativos como `auth_success`. Hoy el matcher los filtra, pero cualquier cambio de matcher los dejaría pasar en el nivel `waiting`. Conviene una allowlist explícita (`permission_prompt`, `agent_needs_input`), con el resto como `info`.

7. **medium**: el plan no valida la causa del síntoma "se acumulan estando con foco" (design.md § Risks, tasks 4.5). `notifications.ts:6` ya revisa el foco. Las únicas fuentes sin ese chequeo son `linear/mod.rs:1717` y `clickup/poller.rs:934`. Otra hipótesis es que GNOME guarda en la bandeja lo enviado sin foco. No hay tarea que lo distinga; propongo loguear `focused` en cada envío durante el walk.

8. **low**: el nombre de la función backend no coincide entre artefactos. design.md D1 dice `send_policy(app, kind, …)` y implementation.md paso 5 dice `send_info(app, title, body)`. Hay que unificar el nombre y la firma.

9. **low**: la ventana `global` compartida pierde asignaciones (spec "Per-session limit"). Una asignación de ClickUp silencia una de Linear dentro de 5 minutos, y cada poller ya agrupa sus asignaciones por poll. Conviene una ventana por tracker, o ninguna.

10. **low**: posible carrera en el `lastSent` del frontend (design.md D1). Si `notify` hace `await invoke(...)` entre leer y escribir `lastSent`, dos eventos simultáneos pasan el límite. Por ejemplo, `Stop` y `agent:background-completed` llegando juntos. Lo seguro es decidir y registrar de forma síncrona después del `await isFocused()`, y cubrirlo con un test.

11. **low**: las sesiones Codex nunca generan `attention` ni `input`. El adapter no instala hooks `Notification` ni `PermissionRequest` (`agents/codex/adapter.rs:341-348`). Cuando un Codex espera aprobación, no se notifica. La spec debería declarar esa cobertura explícitamente.

12. **low**: faltan tests en tasks.md. No cubren el mapeo de `agent_needs_input` y `permission denied`, el Stop de Codex sin `background_tasks`, el fallo de `isFocused` (que debe tratarse como sin foco) ni el guardado del select en Settings.

13. **low**: falta un detalle de implementación en `Config` (implementation.md paso 4). El campo nuevo también va en `impl Default for Config`, no solo con `#[serde(default = …)]`. Además conviene un enum serde con fallback a `waiting`, en lugar de un `String` libre.

14. **low**: el `lastSent` del frontend nunca se poda cuando se borran sesiones. Es una fuga pequeña; se puede limpiar en `session_end`.

15. **info**: el rollback es seguro. `merge_config_over` tolera la key sobrante (`commands/config_misc.rs:44`), y revertir solo deja `notification_level` huérfano en el config. No encontré riesgos de seguridad: el título y el body de las notificaciones no cambian.

VERDICT: REVISE
