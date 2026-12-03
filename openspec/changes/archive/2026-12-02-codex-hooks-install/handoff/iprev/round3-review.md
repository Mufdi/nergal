Este plan todavía no está listo: el arreglo del Codex anidado (el issue high de la ronda 2) solo cubre los efectos que dependen de `top_level`, y todos los demás efectos de esos eventos siguen cayendo en la sesión anfitriona.

**Estado de los issues de la ronda 2**
- **#2 a #4 y #6 a #9 resueltos:**
  - Se especifica `send_hook_event_with` con un socket temporal.
  - El fallback lee solo `NERGAL_SESSION_ID` y revisa el socket antes del walk.
  - El dialog espera los dos probes (`allSettled`) y deshabilita "Configure" cuando no hay ningún target ejecutable.
  - El transport pasó a MODIFIED y `PermissionRequest` a REMOVED.
  - La limitación de `CODEX_HOME` con GNOME quedó documentada.
  - El copy del notice es una constante con su test.
  - El efecto de `user_prompt_submit` está reconocido en design y en el walk.
- **#1 resuelto a medias:** ver el issue 1.
- **#5 resuelto a medias:** ver el issue 6.

---

1. **high: un Codex anidado sigue alterando la sesión anfitriona, porque "not top-level" no cubre `SessionEnd`, `SessionStart`, el log de sesión ni el frontend.**
   - **Dónde:** design.md § Decision 9, el requirement "Nested agents do not act as the session's top-level agent" y implementation.md § Execution order, paso 0.
   - **Por qué ocurre:** el requirement solo impide registrar el conversation id, actualizar el estado del turno y el drain.
     - `SessionEnd` nunca lleva `agent_chain`: `wants_agent_chain` acepta solo `SessionStart` y `Stop` (`src-tauri/src/hooks/cli.rs:102-107`). Por eso `is_top_level_chain` devuelve `true` sin chain (`server.rs:1277-1279`).
     - Implementation.md aplica la regla del tag en `:1276` y en los handlers `:1403-1426` y `:1525-1550`. No menciona el cálculo de `top_level` en `handle_hook_line` (`server.rs:766-780`), que alimenta `record_turn_end_owner` y `disarms_on_session_end` (`server.rs:1611-1620`).
   - **Efectos sin gate en la sesión anfitriona**, aunque el tag funcione:
     - `finalize_session_obsidian(db, nergal_session_id)` corre siempre en `SessionEnd` (`server.rs:1622`). `claim_finalization` deja finalizar una sola vez por proceso (`src-tauri/src/obsidian/post_session.rs:39-44`). Resultado: el `SessionEnd` del `codex exec` cierra el log y el MOC de la sesión de Claude Code a mitad de su vida, y el cierre real ya no finaliza nada.
     - `SessionStart` abre una entrada nueva del log de sesión en la sesión anfitriona (`server.rs:1585-1600`). Cada evento registrable del Codex anidado se agrega a ese log (`server.rs:1557-1563`).
     - `hook:event` se emite siempre (`server.rs:1553-1556`). En el frontend, un `stop` anidado pone la sesión en `idle`, cierra las filas de tools abiertas, incluida la del Bash que está corriendo el `codex exec` (`closeMainToolRowsAtom`), y lanza "Claude stopped" (`src/stores/hooks.ts:162-197`). `session_end` hace algo parecido (`hooks.ts:205-211`).
   - **Cuándo pasa:** en cada ronda del evaluador codex de iterative-plan-review corrido desde una sesión de Claude Code en Nergal, una vez aprobados los hooks.
   - **Arreglo:** con el tag `--agent codex` ya disponible, descartar entero en `handle_hook_line`, antes de `process_event`, todo evento cuyo `nergal_agent` difiera del agente de la sesión. Hacerlo con un helper puro testeable, por ejemplo `is_foreign_agent_event(tag, session_agent)`. Agregar scenarios: "un `SessionEnd` anidado no finaliza ni desarma la sesión" y "un evento con agente distinto no emite `hook:event`".

2. **medium: el scenario "Nested codex under a Claude Code session is not top-level" falla con la implementación que implica el plan.**
   - **Dónde:** el delta de codex-adapter (cadena `shell, claude, codex` → `false`) y tasks 2.3 ("Count `codex` processes in `agent_chain`").
   - **Por qué falla:**
     - El formato que viaja es un solo bool por entrada (`"claude": bool`, `cli.rs:122`, `server.rs:1236`).
     - `is_top_level_chain` cuenta runs de entradas marcadas que son consecutivas (`server.rs:1283-1290`).
     - Si `codex` se marca con el mismo bool, `claude` y `codex` contiguos forman una sola run, y la función devuelve `true`.
   - **Arreglo, una de dos:**
     - Escribir el scenario con la cadena real, `shell, claude, bash, codex`.
     - Hacer runs por tipo de agente. Eso cambia el wire format en `attach_agent_chain` y `parse_agent_chain`, y el plan no lo lista.
   - **Falta también:** fijar qué cuenta como proceso `codex` y testear la cadena de una instalación npm: wrapper `node …/bin/codex` más el binario nativo `codex`, contiguos. Si el wrapper y el nativo quedan como dos runs, las sesiones de Codex top-level se clasifican como anidadas. Entonces pierden turn owner, drain y pull-marker.

3. **low: los scenarios de `CODEX_HOME` necesitan mutar el entorno, y el plan no define un seam puro.**
   - **Dónde:** "CODEX_HOME selects the file" y el scenario de transport "with `CODEX_HOME` set to `<dir>`".
   - **Por qué importa:** el crate es edition 2024 (`src-tauri/Cargo.toml:4`), donde `std::env::set_var` es `unsafe`. Además corre en paralelo con otros tests. Ningún test del repo muta el entorno hoy.
   - **Arreglo:** un resolver puro `resolve_codex_hooks_path(codex_home: Option<OsString>, home: Option<PathBuf>)`. Que `transport()` y el install lo usen, y testear el resolver.

4. **low: las sesiones de Codex top-level ahora reciben el `Stop` del frontend con copy de Claude Code.**
   - Con los hooks instalados, cada `Stop` de Codex dispara `notify("Claude stopped", …)` (`src/stores/hooks.ts:197`), además de `closeMainToolRowsAtom` y la activity "Stopped".
   - Design.md § Risks solo reconoce el efecto de `user_prompt_submit`, y el walk 5.6 no lo revisa.
   - **Arreglo:** un título según el agente, o al menos documentarlo y agregar un paso al walk.

5. **low: el delta de setup-wizard se contradice sobre el probe de Codex que rechaza.**
   - El requirement MODIFIED dice "A probe that rejects SHALL make its target ignored".
   - El scenario "Rejected Codex probe" exige mostrar `no home` para Codex.
   - "Codex target of the launch dialog" abre el dialog con cualquier `error` de Codex sin exigir `codex_installed`, mientras que el requirement de lanzamiento sí lo exige.
   - Hay que unificar ambas reglas.

6. **low: residuos de rondas anteriores.**
   - El scenario "Malformed top-level hooks value is normalized" sigue con un título que contradice su cuerpo, y tasks 1.1 lo repite (abierto desde la ronda 1 #12).
   - `openspec validate codex-hooks-install --strict` falla. Hay dos warnings nuevos por más de 500 caracteres: "nergal hook send is quiet outside a Nergal session" y "Codex target of the launch dialog".
   - En design.md, las decisiones van numeradas 9, 10, 8.

**Lo que sí coincide con el código:**
- `send` captura `stop --agent codex` con `trailing_var_arg` (`src-tauri/src/main.rs:34-39`).
- `classify` sigue reconociendo los comandos con `--agent` por el prefijo `nergal hook` (`hook_trust.rs:17`, `:50-53`).
- `record_cc_conversation_id` ya ignora sesiones que no son de Claude Code (`server.rs:1312`).
- `hook_event_names` es solo declarativo, así que sacar `PermissionRequest` no rompe nada (`agents/codex/adapter.rs:341`).
- El `retain` seguido de `push` conserva las posiciones (`agents/codex/setup.rs:79-89`).

VERDICT: REVISE
