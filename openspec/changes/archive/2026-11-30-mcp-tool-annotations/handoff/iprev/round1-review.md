Warning: this sign-in ends between 2026-12-04 and 2026-12-07 (in 4 days at the earliest). Renewing it does not move those dates. Run claude auth login before then, or use claude setup-token for unattended jobs.
La review sigue abajo. Leí la lógica de Codex en `mcp_tool_call_0171.rs`. Los anchors principales del plan son correctos, salvo dos desvíos de líneas que anoto en el punto 9:

- `requires_mcp_tool_approval` está en `:2855`. Con `readOnlyHint: true` corta antes de mirar `openWorldHint`.
- Si falta `destructiveHint` u `openWorldHint`, el default es `true`, y eso exige approval.
- `AskForApproval::Never` rechaza con "MCP tool call requires approval, but approval policy is never" (`:1892-1899`).
- La tabla propuesta deja a las 15 tools en `NotRequired` en modo `Auto`.

Los problemas están en lo que el plan no analiza.

## Issues

1. **High — `send_to_session` está mal descrito y el plan omite su impacto de seguridad (design D2, Risks).** D2 dice que la tool "change[s] local Nergal state". No es así: `messaging.rs:322-323` llama a `delivery::drain_idle`, y `AppBridge::wake_idle` (`delivery.rs:32-40, 84+`) pega una nota en el PTY del agente destino y la submitea. Es decir, inyecta un turno de prompt en otra sesión viva, que puede estar corriendo en Bypass o con `--ask-for-approval never`. Hoy, en el preset default de Codex, el prompt de approval por llamada es el único human-in-the-loop sobre esa inyección. Con `destructiveHint: false` y `openWorldHint: false` ese gate desaparece: un Codex con prompt injection (por un archivo del repo o por contenido recibido con `read_messages`) puede mover otras sesiones sin supervisión, y el loop A→B→A queda sin humano en el medio. La decisión puede sostenerse por los controles que ya existen: kill-switch `cross_session.enabled` (default-off), participant gate, hop cap, budget, deadline, dedup, `sanitize_for_pty` y el framing "advisory" en `read_messages`. Pero el plan tiene que decirlo. Hace falta una entrada en Risks que nombre la inyección en el PTY, reconozca que se elimina el gate de Codex y liste esos controles como mitigación. D2 también debe corregir la descripción de lo que hace la tool.

2. **Medium — El cambio de comportamiento en Claude Code no está analizado (proposal Impact, design Risks).** Claude Code es el agente principal que lanza Nergal, y el plan solo dice "Claude Code and other MCP clients receive the same hints" / "Codex and Claude Code read them". Hay que verificar y documentar qué hace CC con `readOnlyHint: true`: concurrency-safe (llamadas paralelas), y si las permite sin prompt en plan mode o auto mode. Si las permite, `get_session` (que puede lanzar una llamada headless pagada, `summary/runner.rs:130-143`) pasa a correr sin gate también en CC. El paralelismo de por sí es inocuo, porque el shim es estrictamente secuencial (`shim.rs:55-115`, request→response en lockstep), pero eso también hay que dejarlo escrito. No pude verificar el comportamiento interno de CC desde el repo. Falta además un paso del walk con CC.

3. **Medium — La tarea 1.2 no es Red y la aserción es tautológica (tasks 1.2, implementation "Execution order").** `degraded_response` ya devuelve `super::tool_definitions()` tal cual (`shim.rs:160-161`), así que comparar los valores JSON completos contra `tool_definitions()` pasa antes del Green. Un test "Red" que nace verde no prueba nada del cambio. Conviene extender el test que ya existe, `degraded_tools_list_matches_registry` (`shim.rs:227`), a igualdad de valores completos, sin crear un archivo nuevo, y no presentarlo como Red. La garantía real ("el shim devuelve annotations") ya la cubre el test 1.1 sobre `tool_definitions()`.

4. **Medium — Al walk manual (2.3/2.4) le faltan precondiciones, y puede dar un falso negativo o un falso positivo.** Falta indicar:
   - (a) MCP server habilitado (default-off) y cross-session messaging habilitado (default-off). Sin esto, `send_to_session` devuelve `cross_session_disabled` aunque el approval funcione.
   - (b) `codex --version` ≥ 0.171.
   - (c) instalar con `pnpm tauri build --bundles deb` + `dpkg -i` y **reiniciar la app**, porque el daemon es quien sirve `tools/list`.
   - (d) abrir una sesión de Codex **nueva**, porque Codex lee `tools/list` al arrancar el MCP server.
   - (e) dejar la sesión destino idle para ver "delivered".

   Además, el walk cubre solo 2 de los 5 tools que cambian estado. Hay que agregar `create_worktree_session` + `cancel_worktree_request` bajo Accept edits.

5. **Low-Medium — El texto del spec fija un universal que se puede romper.** "A tool with `readOnlyHint: false` SHALL also state `destructiveHint: false`, because no Nergal tool deletes or overwrites user data" convierte una observación de hoy en un requirement. Una tool destructiva futura y legítima violaría el spec, o la empujaría a declararse falsamente no destructiva. Mejor redacción: "SHALL state `destructiveHint` explicitly; values per the table".

6. **Low — Falta un test que proteja el objetivo, no solo la tabla (design D3).** El test 1.1 fija valores, pero no expresa por qué. Conviene agregar un test que replique el predicado de Codex en modo `Auto` (readOnly → false; si no, `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) y afirme que ninguna tool requiere approval. Así, si alguien cambia `openWorldHint` de `send_to_session`, el test le avisa que rompe Accept edits, en vez de solo pedirle actualizar la tabla. Además, comparar el objeto `annotations` completo contra el JSON esperado (no campo por campo) detecta claves extra o mal escritas.

7. **Low — `get_session` con `readOnlyHint: true` no cumple la semántica del spec MCP ("does not modify its environment").** Escribe el cache de summaries en la DB (`runner.rs:147-154`) y consume cuota de un modelo externo. Risks lo menciona solo para el modo default. Si un usuario configura en Codex `approval_mode = "writes"`, para pedir approval en todo lo que no es read-only (`mcp_tool_call.rs:2877-2879`), la única tool que cuesta dinero se salta su opt-in. Se puede aceptar, pero hay que documentar ese caso.

8. **Low — El objetivo "under every Nergal preset" depende de que strict auto review esté apagado.** Con `strict_auto_review` activo, Codex ignora las annotations y siempre pide approval (`mcp_tool_call.rs:1728-1743`). Con `never`, eso termina en rechazo. Los presets de Nergal no lo activan, pero el design debe anotar esa condición.

9. **Low — Errores menores en "Verified codebase facts".**
   - El parity test del shim está en `shim.rs:227`, no en `:225`.
   - El `#[path]` del módulo de test nuevo tiene que ir al nivel de archivo de `shim.rs`. Si se declara dentro del `mod tests` inline (`shim.rs:198`), la ruta se resuelve a `src/mcp/shim/tests/...` y no compila.
   - `get_session` → `maybe_spawn`: el plan cita `directory.rs:173` en un lado y `:206` en otro. Hay que unificar.

10. **Low — Faltan rollout y rollback.** Agregar las annotations o revertirlas no tiene migración y es reversible con un revert. Pero las sesiones de Codex y CC abiertas antes del upgrade (o del rollback) siguen con el `tools/list` viejo hasta reiniciarse, y el daemon necesita que se reinicie la app. Una línea en Impact/Risks alcanza.

VERDICT: REVISE
