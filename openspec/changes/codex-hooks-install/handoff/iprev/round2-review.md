## Revisión del plan, ronda 2: openspec change `codex-hooks-install` (FRI-652)

De los 12 issues de la ronda 1, el plan resolvió 11. El #12 quedó a medias. Los cambios nuevos traen un problema high: la instalación global de hooks en Codex no tiene en cuenta los Codex anidados dentro de una sesión de Nergal.

**Estado de los issues de la ronda 1**
- **Resueltos (1 a 11):**
  - `UserPromptSubmit` usa `send user-prompt`, con un scenario que lo fija.
  - El probe devuelve un campo `error` y el dialog lo muestra.
  - Los requirements de setup-wizard pasaron a `## MODIFIED`.
  - `send` sale con 0 y tiene fallback por ancestor-env.
  - El orden y la falla parcial están definidos.
  - El copy es por target, se resuelve `CODEX_HOME`, el notice dice "relaunch Nergal", la seam `install_then` está especificada y el riesgo de trust por posición quedó documentado.
- **#12 sin resolver:** ver el issue 5.

---

1. **high: los eventos de un Codex anidado en una sesión de Nergal se aplican como eventos top-level de la sesión anfitriona.** Afecta design.md § Risks, bullet 3, y el requirement "nergal hook send is quiet outside a Nergal session".
   - **Por qué ocurre:**
     - El plan solo contempla Codex standalone (con Nergal cerrado) y el `codex exec` interno.
     - No contempla un `codex exec` o `codex review` lanzado desde una sesión de Claude Code dentro de Nergal, que es el flujo del evaluador codex de iterative-plan-review. Ese proceso hereda `NERGAL_SESSION_ID`.
     - Con los hooks globales instalados y aprobados, el bind lo acepta: los ancestros resuelven a la shell de la sesión (`src-tauri/src/hooks/server.rs:415-429`).
     - `is_top_level_chain` solo cuenta procesos `claude` (`server.rs:1276-1290`, `src-tauri/src/platform_proc.rs:564`). Un `codex` anidado bajo `claude` da una sola run, así que el evento se trata como top-level.
   - **Qué se rompe:**
     - **Resume de Claude Code:** el `SessionStart` del Codex anidado llama a `record_cc_conversation_id` (`server.rs:1421-1426`). Un UUID de thread de Codex pasa `is_valid_conversation_id` (`src-tauri/src/agents/claude_code/conversation.rs:12-16`) y sobrescribe el `agent_internal_session_id` de la sesión de Claude Code. El resume siguiente apunta a una conversación que no existe.
     - **Estado del turno:** el `Stop` anidado sobrescribe `last_assistant_message` y el pull-marker del transcript con el rollout de Codex (`server.rs:1403-1418`). También puede disparar el drain de cross-session delivery a mitad del turno de Claude Code (`server.rs:1525-1550`), lo que escribe input en el PTY en un momento incorrecto.
     - **Sesiones de Codex:** un Codex anidado dentro de una sesión de Codex tampoco se detecta.
   - **Arreglo:** marcar `codex` como proceso agente en `agent_chain`/`is_top_level_chain`, o etiquetar el comando (`--agent codex`) y degradar en el server los eventos cuyo agente no coincide con el de la sesión.
     - Se decide antes del primer install: cambiar el texto del comando después obliga a re-aprobar en `/hooks`.
     - Falta un scenario ("nested codex under a Claude Code session is not top-level") y un test sobre `is_top_level_chain`, que es pura y testeable.

2. **medium: el scenario "No socket" no tiene un test que se pueda correr sin riesgo.** Afecta implementation.md § Execution order, paso 0 ("and `main.rs:85-89` if the exit code lives there"), y tasks 2.1.
   - `main.rs:79-89` saca el socket del IPC dir real del usuario.
   - Un test a nivel de binario en la máquina de desarrollo, con Nergal abierto, se conecta al `hook.sock` vivo y le inyecta un evento falso.
   - Si la política "exit 0 en NotFound/ConnectionRefused/sin session id" queda en `main.rs`, no tiene test.
   - **Arreglo:** una función testeable `send_hook_event_with(socket_path, input, env_sid, ancestor_lookup) -> Result<Outcome>` que clasifique el `io::ErrorKind`, con un socket temporal inexistente en el test. `main` solo mapea el resultado a un exit code.

3. **low: el fallback por ancestor-env no fija las keys ni el orden.**
   - El spec dice "the same walk the MCP shim uses", y implementation.md cita la llamada con `["NERGAL_SESSION_ID", "CLAUDE_CODE_SESSION_ID"]` (`src-tauri/src/mcp/shim.rs:41`).
   - `CLAUDE_CODE_SESSION_ID` es un id de conversación de Claude Code, no un session id de Nergal; enviarlo como `nergal_session_id` es incorrecto. El bind lo rechaza, pero genera ruido en el rejection log.
   - **Arreglo:** usar solo `["NERGAL_SESSION_ID"]`.
   - Además, `ancestor_env` refresca el environ de todos los procesos (`platform_proc.rs:490-495`). El spec debería exigir el check del socket antes del walk, para no pagarlo en cada hook de un Codex standalone.

4. **low: el dialog queda indefinido cuando el único target es un Codex con error, y faltan detalles de la secuencia de probes.** Afecta el delta de setup-wizard, "Codex target of the launch dialog" y "Malformed Codex file is shown".
   - Hoy `canConfigure` devuelve `binary_on_path` (`src/lib/hooksSetup.ts:7-9`). Sin targets ejecutables, "Configure" queda habilitado y Enter no invoca nada.
   - Falta especificar que "Configure" se deshabilita cuando no hay ningún target ejecutable.
   - El dialog tiene que esperar a los dos probes (`allSettled`) antes de decidir si abre. Hoy hay un solo `invoke` (`src/components/setup/HooksSetupDialog.tsx:26-40`).
   - Falta definir qué pasa si el probe de Codex rechaza (por ejemplo, sin home): ¿cuenta como "no necesita setup"?

5. **low: el issue #12 de la ronda 1 sigue abierto, y el delta MODIFIED tiene contradicciones residuales.**
   - El scenario "Malformed top-level hooks value is normalized" sigue con ese título aunque ahora exige un error. Tasks 1.1 lo repite.
   - En el delta MODIFIED de setup-wizard, "Probe error sees no dialog" sigue hablando de "the probe" en singular, y "Enter configures" solo nombra `setup_hooks`.
   - `openspec validate --strict` falla por el warning de más de 500 caracteres en "Codex hooks status probe".

6. **low: un requirement vigente de codex-adapter, que el delta no modifica, contradice el comando nuevo.**
   - "Hook event arrives via shared Unix socket" (`openspec/specs/codex-adapter/spec.md:17-22`) fija `nergal hook send pre-tool --agent codex`.
   - `transport()` sigue con `~/.codex/hooks.json` hard-coded, sin `CODEX_HOME` (`src-tauri/src/agents/codex/adapter.rs:335-338`).
   - El transport declara `PermissionRequest` (`adapter.rs:346`; spec `:57-72`), pero el install nunca lo escribe.
   - **Arreglo:** pasarlo a MODIFIED o decidirlo junto con el issue 1.

7. **low: `CODEX_HOME` se resuelve desde el entorno del proceso de Nergal.**
   - Si se lanza desde GNOME, Nergal normalmente no ve las variables definidas en el rc de la shell, mientras que las sesiones de Codex en el PTY sí.
   - El install escribe en `~/.codex` y Codex lee `$CODEX_HOME`. El trust probe también usa el entorno de Nergal (`src-tauri/src/agents/codex/hook_trust.rs:130-138`), así que coincide en el error: el notice pide `/hooks` y `/hooks` no muestra nada.
   - La decisión del user se cumple; basta documentar la limitación en design.md § Risks.

8. **low: el scenario del notice no tiene test.** "Notice for hooks that need attention" exige que el texto contenga `/hooks`, `relaunch Nergal` y `[features]`, pero tasks 4.4 dice "no test beyond the type check". El copy está inline en JSX (`src/components/session/CodexHookNotice.tsx:34-38`). **Arreglo:** extraer el copy a una constante en `src/lib/` y testearla con vitest.

9. **low: el plan afirma "the server ignores that event", y no es exacto.**
   - El server emite `hook:event` antes del `match` (`server.rs:1553-1556`).
   - El frontend sí reacciona a `user_prompt_submit` (`src/stores/hooks.ts:248-255`): limpia `pendingAttention` y `pendingAsks` y agrega una activity.
   - Para Codex es un comportamiento nuevo, probablemente deseable. Hay que reconocerlo en design.md y en el walk.

**Lo que sí coincide con el código:**
- El server descarta los eventos sin `nergal_session_id` (`server.rs:1391-1397`), así que el exit 0 silencioso sin id no rompe ningún flujo existente de Claude Code.
- El merge retain-then-push conserva las posiciones.
- `write_atomic` y el backup previo protegen ante una falla parcial.
- Los comandos son constantes, así que no hay superficie de inyección.

VERDICT: REVISE
