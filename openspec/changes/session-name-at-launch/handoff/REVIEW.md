## Adversarial (opus) — Claude Code part

### Important
- [openspec/changes/session-name-at-launch/specs/codex-adapter/spec.md:226] El requisito "A fresh Codex session is renamed after its first completed turn" no tiene implementación ni tests. El diff no toca `mcp/delivery.rs`, `agents/state.rs`, `hooks/server.rs` ni crea `agents/codex/launch_rename.rs`. Ninguno de estos escenarios tiene un path:line que lo implemente:
  - Rename after the first Stop with an empty draft
  - Deferred while the draft is dirty
  - Retried at the next Stop
  - Not sent before the first Stop
  - Not sent on resume
  - Sent at most once
  - A relaunch of the same session re-arms
  - Draft state follows the last input
  - Lone modifier keys do not dirty the draft
  - Nergal's own pastes follow the same rule
  - Scroll and mouse writes dirty the draft
  - Mouse without reporting does not dirty the draft
  - Deferred when another paste is in flight
  - Deferred when the session is not ready for a wake
  - A failed submit stays pending
  - A teardown removes the pending rename
  - A manual rename removes the pending rename
  - Untrusted hooks give no rename

  Los grupos 1, 4, 5 y 6 esperan el spike 0.1. El change no se puede archivar en este estado. La alternativa es partir el change y mover el delta de Codex a otro.
- [src-tauri/src/agents/claude_code/adapter.rs:224] Ahora `--name=` se pasa en cada launch, sin gate de versión ni fallback. Esto rompe el lanzamiento de toda sesión CC. Escenario: un usuario tiene un Claude Code anterior al flag, sin auto-update. Supuesto no verificado: el parser de CC rechaza opciones desconocidas con "unknown option". La sesión muere al arrancar, también en resume. Antes arrancaba sin problema. La spec no declara una versión mínima de Claude Code. `refresh_version` (adapter.rs:212) ya existe y podría servir de gate.
- [src-tauri/src/pty.rs:1728] Riesgo con el resume de una sesión sin turnos. `holds_conversation` (conversation.rs:95) dice que CC rechaza `--resume` sobre un transcript de solo metadata. Supuesto no verificado: `--name` hace que CC escriba una entrada de título al arrancar, antes del primer prompt. Escenario: el usuario crea una sesión, no escribe nada y reinicia Nergal. `pick_resume_id` encuentra el stub y devuelve su id, porque `resolve_resume_id` no tiene predecesor. `claude --resume <stub>` falla. Antes no existía el archivo, así que el launch era fresh. Ningún paso del walk 7.5 cubre este caso.

### Nits (max 5)
- [src-tauri/src/agents/claude_code/adapter_args_tests.rs:84] `spawn_appends_the_name_after_the_resume_args` usa `if let Ok(spec)`. En CI, sin `claude` en PATH, no verifica nada. El orden después de `--resume` queda probado solo en la máquina local.
- [src-tauri/src/agents/claude_code/adapter.rs:105] `cc_name_args` limpia el nombre inline. `implementation.md` y la tarea 1.4 piden un `clean_session_name` compartido en `agents/mod.rs`. Cuando llegue Codex habrá dos limpiadores del mismo nombre.
- [openspec/changes/session-name-at-launch/tasks.md:375] La tarea 5.5 sigue sin marcar, pero ya está implementada en `pty.rs:1724-1738`.
- [src-tauri/src/pty.rs:1117] La primera frase del doc comment repite el whitelist que el código ya expresa. Solo es WHY la parte de `=` (zsh), `~` (tilde) y "Session names reach here".
- [src/lib/deepLinkRouter.ts:411] Los deep links crean sesiones llamadas "New session". Ahora ese nombre genérico llega a CC como título fijo. Supuesto no verificado: así oculta el `ai-title` en el picker `/resume`. Con `resume_pick`, el nombre también se aplica a la conversación elegida, aunque pertenezca a otra sesión.

### Verdict
PASS with Important findings

## Adversarial (opus) — Codex part

### Important
- [src-tauri/src/pty.rs:2819, :2902, :2997] El cambio invierte el orden de los locks y puede colgar la app. `note_input` llama a `has_session_pty`, que toma `session_ptys`. En `terminal_input_inner`, `terminal_scroll_inner` y `terminal_mouse_button_inner` el guard de `instances` sigue vivo en ese momento. Rompe el orden documentado `session_ptys -> instances` (`pty.rs:1806`), que siguen `start_claude_session` (async, hilo tokio) y `kill_session_aux_shells`. Escenario: el usuario escribe o hace scroll en la sesión A, que corre en el main thread porque es un comando sync. Al mismo tiempo arranca la sesión B, por ejemplo un worktree vía MCP o una sesión con prompt de lanzamiento. Ese arranque toma `session_ptys` y espera `instances`. Ambos hilos quedan bloqueados para siempre y la UI se congela. Cada evento tiene poca probabilidad, pero cada tecla y cada tick de rueda abre la ventana.

- Conformidad con el spec: todos los escenarios de `codex-adapter` y `cc-adapter` tienen un path y un test o un paso de walk. El cableado del `Stop` (`hooks/server.rs:1551-1552`, la nota antes del drain) solo tiene review y walk, como acepta la tarea 6.1. No hay filas "no encontrado".

### Nits (max 5)
- [openspec/changes/session-name-at-launch/design.md:15, implementation.md:13] Hay drift en los artefactos. El Non-Goal dice "No change to the sidebar manual rename" y la implementación dice "stays unchanged". El código y §"Manual rename for Codex" sí cambian el rename manual de Codex.
- [src-tauri/src/mcp/delivery.rs:316-345] Incoherencia entre agentes. Claude Code omite el nombre por defecto `New session` (`DEFAULT_SESSION_NAME`). Codex sí pega `/rename New session`. Las sesiones creadas por deep link sin primera línea (`deepLinkRouter.ts:216, :411`) reciben ese título genérico.
- [src-tauri/src/agents/state.rs:168, workspaces_sessions.rs:790-793] El rename manual pendiente se guarda como "launch rename" (`arm_launch_rename`, `launch_renames`). El log `"launch rename paste failed"` también sale en el path manual. Hay un solo concepto con dos nombres. Además, el campo `pub launch_renames` permite mutar el mapa sin pasar por los métodos.
- [src-tauri/src/mcp/delivery.rs:338-341] Puede haber una carrera con el settle. El `on_settled(true)` de un launch rename en vuelo hace `disarm`. Si el usuario renombra a mano dentro de esos 250 ms, el marcador está tomado y el rename manual se re-arma. El settle lo borra y el rename manual se pierde. La ventana es corta.
- [src-tauri/src/commands/workspaces_sessions.rs:785, pty.rs:2533] Usa el literal `"codex"` y `pty.rs` usa `AgentId::codex()`: hay dos formas para la misma comparación. En `terminal_paste_inner` hay un clone innecesario de `session_id` y `text`, un residuo de la extracción mecánica.

### Verdict
PASS with Important findings
