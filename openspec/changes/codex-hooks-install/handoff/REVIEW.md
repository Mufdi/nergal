## Adversarial (opus)

El rango `1836a7be..HEAD` solo contiene los tests en rojo y el plan. La implementación está sin commitear en el working tree. Por eso revisé `git diff 1836a7be`, que incluye el working tree.

### Important
- [src/lib/hooksSetup.ts:79] `done` exige que cada target sea `runnable` y termine en `ok`. Un target con error de probe nunca se invoca, pero igual bloquea el cierre.
  - **Rompe:** el spec `setup-wizard` dice "close only when every invoked target succeeded" y "On success of every invoked command the dialog closes".
  - **Escenario:** Claude Code necesita setup y el `hooks.json` de Codex está malformado. El usuario pulsa Configure y Claude Code queda bien. El diálogo sigue abierto, Configure queda deshabilitado y no aparece el toast. Solo queda pulsar Skip.
  - `evidence.md` lo registra como "deviation", pero los specs no se actualizaron.
- [openspec/changes/codex-hooks-install/tasks.md:10] La tarea 2.1 está marcada `[x]` y dice que hay handler tests para "no `hook:event`, no finalize or disarm, no log entry". Esos tests no existen.
  - `server_foreign_agent_tests.rs` solo cubre la tabla de verdad del helper. `evidence.md` lo admite: "No handler-level test exists".
  - **Rompe:** la regla de config de openspec que pide verificar cada `[x]` contra el código.
  - **Escenario:** alguien mueve `foreign_to_session` después de `record_turn_end_owner` y ningún test falla. Hoy esos tres escenarios del spec solo los cubre el walk 5.6.
- [src/lib/codexHookNoticeCopy.ts:2] El aviso siempre pide "To set them up, relaunch Nergal".
  - `classify` devuelve `Unknown` cuando no hay hooks de Nergal, y el aviso se oculta en ese caso. Entonces, cuando el aviso es visible, los hooks ya están instalados.
  - **Rompe:** el spec dice "relaunch Nergal ... if one is missing". El copy quita esa condición.
  - **Escenario:** el usuario configura Codex y abre una sesión. El aviso le pide relanzar Nergal sin necesidad. Al relanzar no aparece el diálogo y el usuario no sabe qué falló.
- [src-tauri/src/hooks/cli.rs:29] Las sesiones de Claude Code ahora pasan por `ancestor_env`. Esa función refresca el `environ` de todos los procesos del sistema.
  - **Rompe:** Claude Code siempre tiene `NERGAL_SESSION_ID` en el env y no necesita el fallback. Antes, `send` enviaba el evento sin sid y el servidor lo descartaba sin costo.
  - **Escenario:** el usuario corre `claude` en una terminal externa con Nergal abierto. Cada evento de hook escanea `/proc/*/environ` completo y después sale `Quiet`.
  - El walk debería limitarse a `agent.is_some()`, o sea a los hooks de Codex.
- [docs/hooks.md:59] La doc viva del sistema de hooks solo describe Claude Code: el diálogo de launch, `nergal hook send` y el `.bak`. Le faltan:
  - el target Codex y su ruta `hooks.json`;
  - el argumento `--agent codex`;
  - el exit 0 silencioso sin socket o sin sid;
  - el descarte de eventos de otro agente.
  - **Rompe:** la regla de que `docs/` es documentación técnica viva.
  - **Escenario:** alguien debuggea por qué un hook no falla fuera de Nergal y la doc no lo explica.

### Nits (max 5)
- [src/components/setup/HooksSetupDialog.tsx:109] El texto dice "Activities, Tasks, plan review and questions" también cuando el único target es Codex. Codex no tiene plan review ni ask-user, porque `PermissionRequest` quedó fuera.
- [src/components/setup/HooksSetupDialog.tsx:73] Si Codex queda bien y Claude Code falla, no hay toast y se pierde la pista de `/hooks`. Solo la cubre después el aviso de la sesión.
- [src-tauri/src/agents/codex/setup.rs:94] `serde_json` compila sin `preserve_order`, así que la instalación reescribe todo el `hooks.json` del usuario con claves en orden alfabético. El orden de los arrays se conserva y la semántica no cambia, pero el diff del archivo del usuario es ruidoso.
- [src-tauri/src/main.rs:36] Ningún test cubre que clap entregue `stop --agent codex` en `args`. El test usa `agent_tag_from_args` directamente. Si se quita `trailing_var_arg` o `allow_hyphen_values`, los seis hooks de Codex fallarían sin que falle ningún test.
- [src-tauri/src/hooks/server.rs:730] El tag es asimétrico. Los hooks de Claude Code no llevan `--agent`, así que un `claude -p` anidado en una sesión Codex sí toca el estado de esa sesión. El spec solo declara el límite Codex-en-Codex.

### Verdict
PASS with Important findings

Revisé los docs públicos de Codex: `async`, `matcher: "*"`, `CODEX_HOME` y `SessionEnd` están soportados, así que el formato de las entradas es válido. No encontré `unwrap`/`expect` fuera de tests, comentarios WHAT ni rutas reales de la máquina en el diff. El copy de la UI está en inglés.
