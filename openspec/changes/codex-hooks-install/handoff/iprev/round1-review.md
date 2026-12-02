## Revisión del plan: openspec change `codex-hooks-install` (FRI-652)

El plan no está listo: hay un problema high y varios medium. Lo más grave es que el hook `UserPromptSubmit` de Codex descarta en silencio las ediciones de plan pendientes de las sesiones de Claude Code.

1. **high: el `inject-edits` async de Codex borra las ediciones de plan y las anotaciones de Claude Code.** Está en design.md § Risks (bullet 1, "Keep the existing Codex shape") y en implementation.md § Per-section plan ("keep `nergal_event_commands`, `canonical_entry` … as they are").
   - **Por qué ocurre:** Codex queda con `UserPromptSubmit` → `nergal hook inject-edits` y `async: true` (`src-tauri/src/agents/codex/setup.rs:103`, `:113`). `inject_edits` hace `take()` de `pending_plan_edit` y `pending_annotations`, y escribe el estado antes de producir la salida (`src-tauri/src/hooks/cli.rs:138-146`). Ese estado es un archivo único y global (`src-tauri/src/hooks/state.rs:18-21`); no depende de la sesión ni del agente.
   - **Qué pierde el usuario:** según la doc pública de Codex, un hook async "can't block or modify the triggering operation", así que Codex descarta la salida. Aun en modo sync, Codex espera texto plano o `hookSpecificOutput.additionalContext`, no el JSON de stdin con `message` reescrito. Resultado: cualquier prompt enviado a Codex consume y descarta las ediciones o anotaciones pendientes de una sesión de Claude Code. Pasa dentro de Nergal y también en sesiones de Codex fuera de Nergal. Claude Code lo corre sync (`src-tauri/src/setup.rs:90-96`).
   - **Arreglo:** cambiar el comando de Codex para `UserPromptSubmit` por un `nergal hook send …`. El evento sigue siendo necesario, porque el trust probe lo exige como busy signal (`src-tauri/src/agents/codex/hook_trust.rs:18`), y el server lo ignora sin efectos (`src-tauri/src/hooks/server.rs:1763`). Conviene hacerlo ahora: `run_codex_setup` no tiene caller, así que nadie tiene hashes trusted que invalidar. Después del primer install, cambiar el comando obliga a re-aprobar en `/hooks`. Falta un scenario que fije el comando.

2. **medium: un `hooks.json` malformado deja a Codex sin hooks y sin ningún aviso.** Está en implementation.md § Per-phase risk ("the dialog shows it") y en el delta de setup-wizard ("A probe error SHALL make the system ignore that target only").
   - El probe corre el mismo merge estricto (design § 4), así que con un archivo malformado el probe falla. El target se ignora y el dialog nunca se abre para Codex. `setup_codex_hooks` no se invoca, así que su error tampoco se muestra.
   - El hook-trust no lo cubre: `classify` devuelve `Unknown` si no hay hooks de Nergal (`hook_trust.rs:66-67`), y el notice no aparece con `Unknown`.
   - La mitigación del plan es falsa. Arreglo: que el probe devuelva un status con un campo `error` y que el dialog lo muestre.

3. **medium: el delta de setup-wizard choca con requirements vigentes que no modifica.** Solo agrega (`## ADDED`).
   - `openspec/specs/setup-wizard/spec.md:81` dice que con `registered: true` "the dialog MUST NOT open". Con Claude Code en `registered: true` y Codex pendiente, el dialog sí abre.
   - `:117` dice que "Configure" SHALL invocar `setup_hooks`, pero el scenario "Only Codex needs setup" pide 0 invocaciones. `:109` y `:140` asumen un solo probe.
   - Arreglo: pasarlos a `## MODIFIED` para que la spec archivada no quede contradictoria. `openspec validate` además avisa que el requirement agregado supera los 500 caracteres.

4. **medium: los hooks globales corren en toda sesión de Codex, también con Nergal cerrado.** El plan no lo menciona.
   - `~/.codex/hooks.json` aplica a cualquier `codex`: sesiones standalone, sesiones con Nergal cerrado y los `codex exec` internos de Nergal (`src-tauri/src/agents/codex/adapter.rs:326-332`).
   - Sin socket, `nergal hook send` sale con código 1 (`src-tauri/src/main.rs:86-89`). Codex marca la corrida como fallida y la reporta en cada evento; `SessionEnd` además corre siempre sync.
   - Claude Code tiene la vía del wrapper condicional (`setup.rs:329-337`); Codex no tiene equivalente. Arreglo: salir con 0 cuando no hay socket o falta `NERGAL_SESSION_ID`, o documentarlo como trade-off aceptado.

5. **medium (supuesto no verificado): el plan da por hecho que los hooks de Codex heredan `NERGAL_SESSION_ID`.** Toda la ruta de eventos depende de eso (`cli.rs:27-34`); sin la variable no se asigna sesión.
   - La doc pública de Codex no dice si los comandos de hook heredan el entorno; solo habla del `cwd`.
   - Codex sí sanitiza el entorno de los MCP servers, y por eso existe el fallback `ancestor_env` en `src-tauri/src/mcp/shim.rs:36-41`. `send_hook_event` no tiene ese fallback.
   - El plan no declara el supuesto; recién lo detectaría el walk 4.6. Arreglo: un spike o una task explícita, o el mismo fallback en `send_hook_event`.

6. **medium-low: la falla parcial con dos targets no está definida.** Está en setup-wizard § "The launch dialog covers Codex hooks" y en tasks 3.3.
   - Falta definir el orden y si se sigue tras la primera falla (secuencial o `allSettled`).
   - Si Claude Code se instala y Codex falla, el dialog queda abierto y no hay toast del éxito parcial. El reintento vuelve a invocar `setup_hooks` (inocuo, pero viola "at most once" si se lee por sesión de dialog).
   - Falta un scenario y un helper puro para eso.

7. **low: el copy del dialog está atado a Claude Code.** El título y la ruta del backup están hard-coded (`src/components/setup/HooksSetupDialog.tsx:89`, `:99`, `settings.json.bak`). El plan solo menciona "paths shown". Hay que cubrir el título y el nombre del `.bak` por target (`hooks.json.bak`).

8. **low: se ignora `CODEX_HOME`.** Codex lee los hooks de usuario desde `$CODEX_HOME/hooks.json`, pero el plan fija `~/.codex/hooks.json` (`adapter.rs:336-338`) y no hay ninguna referencia a `CODEX_HOME` en el repo. Con la variable definida, el install escribe en el archivo equivocado y el probe dice `registered`. El trust probe pasa por `codex app-server`, que sí respeta `CODEX_HOME`, así que no ve los hooks y devuelve `Unknown`: falla silenciosa. Es un caso raro; basta resolver la variable o documentarlo.

9. **low: el notice no tiene una acción real y el hint del flag puede no verse nunca.**
   - El spec del notice pide "rerun Nergal's Codex setup if one is missing", pero no hay forma de hacerlo dentro de la sesión: el dialog solo aparece al lanzar la app. El copy debería decir "relaunch Nergal".
   - No está verificado que `hooks/list` liste hooks cuando `hooks = false`. Si devuelve una lista vacía, el status es `Unknown` (`hook_trust.rs:66-67`, `:99-101`) y el hint de `[features]` nunca aparece.

10. **low: el test de "exactly one refresh" no tiene seam definido.** Tasks 2.1 pide registrar llamadas, pero `request_refresh` usa un `OnceLock` estático y recibe un `AppHandle` (`hook_trust.rs:291-303`). Hay que especificar la seam, por ejemplo un inner `install_then(path, on_success)` testeable sin Tauri.

11. **low: el riesgo de trust por hash está incompleto.** La key de los tests incluye la posición (`hook_trust_tests.rs:11`, `hooks.json:{event}:0:0`). Si la identidad de trust en Codex depende del índice, podar entradas obsoletas o insertar antes de las de Nergal fuerza re-aprobación. El Risk de design.md solo considera el texto del comando.

12. **low: inconsistencias de nombres.** El scenario "Malformed top-level hooks value is normalized" ahora exige un error, así que el título contradice el cuerpo. Además, tasks 1.1 cita "Malformed hooks value fails the install", que no existe en el delta.

**Lo que sí coincide con el código:**
- Las citas de implementation.md son correctas.
- El `which("codex")` del probe es consistente con `detect()` (`adapter.rs:360`).
- `write_atomic` preserva permisos (`atomic_write.rs:46-55`).
- `std::fs::copy` sirve para el backup.
- Las decisiones del user (consentimiento explícito, flujo espejo de Claude Code, sin uninstall, sin tocar `config.toml`, merge estricto) se implementan tal como se decidieron.

VERDICT: REVISE
