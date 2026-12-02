## Adversarial (opus)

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
