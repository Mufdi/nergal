# Revisión independiente: `free-shell-pane` (FRI-644)

Las afirmaciones del lado Rust son correctas:

- `spawn_aux_shell` acepta `cwd: Option<String>` (`src-tauri/src/pty.rs:1988`) y expande `~` en `shell_cwd` (`pty.rs:2015-2032`).
- El spawn es idempotente por `term_id` (`pty.rs:2047-2053`).
- `kill_aux_shell` limpia las tres estructuras (`pty.rs:2126-2155`).
- Los aux shells no reciben `NERGAL_SESSION_ID` (`pty.rs:1230`).

El ruteo de input al PTY también es correcto si se aplica el cambio a `focusedCenterKey`. Tab y `leader .` pasan por `activeEntry` (`terminalService.ts:341-348`, `useKeyboardShortcuts.ts:87,145`), y el plan los manda a la key del pane. No encontré escritura al PTY equivocado ni crash. Sí hay flujos existentes que se rompen y contradicciones en el spec.

## Hallazgos

1. **Medium: hay consumers de "multi-pane" que el plan no revisó.** Varios checks usan `panes.length >= 2` con el sentido de "más de una sesión en panes". D10 solo analiza las collapse keys, y el plan solo corrige `paneTabMarker`. Con `[s1, shell]`:
   - **Menú "Move to tab".** `SessionMenu.tsx:37` y `SessionRow.tsx:105` pasan `paneCount: layout.panes.length`, y `sessionOpenIntent.ts:46` muestra "Move to tab" para `s1`. Luego `moveSessionToTabAction` (`sessionPlacement.ts:50-51`) llama a `closePaneAction`, que D4 rechaza. Resultado: una acción del menú que no hace nada.
   - **Cleanup de git.** `git.ts:334,360` toma la rama `hadMultiplePanes` y no cambia a la siguiente sesión. El usuario queda en `[empty, shell]`, cuando hoy con `[s1]` el cleanup cambia a la sesión siguiente.
   - **Undo de soft close.** `sessionTabs.ts:105,190` (`wasMultiPane`) hace que el undo inserte un pane nuevo con `reopenPaneAt`, sin chequear capacity, en vez de reemplazar como en el caso de un pane.
   - **Preset de layout.** `Workspace.tsx:185` deja de aplicar el preset al cambiar de sesión.

   Hace falta un helper `sessionPaneCount(layout)` y decidir caso por caso, o documentar cada excepción.

2. **Medium: el spec delta contradice requirements que no modifica** (`specs/session-panes/spec.md` vs `openspec/specs/session-panes/spec.md`).
   - "Open a session in a new pane" (`:77`) dice "When the layout holds 1 pane with no session". Choca con el scenario agregado "A session opens into the empty session pane beside a shell".
   - "Close a pane without closing its session" (`:152`) dice "With 1 pane, closing SHALL change nothing". La regla nueva es "the last session pane does not close".
   - "A closed or deleted session leaves its pane" (`:177-179`) choca con las ramas 1-pane vs ≥2 panes y con el undo "when the layout is one empty pane". Con `[s1, shell]` el spec archivado diría que el cleanup no activa ninguna sesión, lo que confirma el hallazgo 1.

   `proposal.md` (Capabilities) lista solo tres requirements modificados; estos tres también necesitan MODIFIED.

3. **Medium: `lastSessionPaneId` se pierde en los helpers que reconstruyen el layout.** Implementation (`paneLayout.ts`) dice que `remember()` solo escribe cuando el pane enfocado es de sesión. Pero tres helpers construyen el objeto nuevo sin spread y descartan el campo:
   - `reopenPaneAt` (`paneLayout.ts:153`)
   - la rama "survivors 0" de `removeSessions` (`:110-114`)
   - `openPaneBeside` (`:83`)

   Caso realista: el shell está enfocado en `[s1, shell, s2]` con `s2` como última sesión, y el usuario deshace un soft close o un delete. Eso llama `reopenPaneAt(..., focus:false)` (`sessionTabs.ts:191`, `pendingDeletes.ts:122`). El fallback elige el vecino izquierdo, `s1`, y entonces:
   - el right panel salta a `s1`;
   - el siguiente click en el sidebar reemplaza el pane equivocado.

   El per-phase risk dice "the result is never a shell", pero el problema es que devuelve la sesión equivocada. Cada helper tiene que conservar el campo, con un test "undo con shell enfocado conserva la última sesión".

4. **Low-medium: contradicción en `removeSessions`.** El plan dice que "with no shell panes the result equals today's" y también pide "keep existing tests green". Pero la regla "keep the first removed pane, `closedPane: false`" reutiliza `pane-0`, y `paneLayout.test.ts:179-183` exige un pane id nuevo (hoy también devuelve `closedPane: true`). Conviene aplicar la regla nueva solo cuando sobrevive un shell pane.

5. **Medium (test coverage): `leader w` y `Ctrl+W` con shell enfocado.** La task 7.1 testea solo el helper puro `focusedShellId`. La regresión que importa es hacer soft close de un `s1` que el usuario no está mirando, y vive en las ramas de los handlers (`shortcuts.ts:511-515` y `:447-448`). Esos handlers se pueden testear: `paneShortcuts.test.ts:50` ya invoca handlers del registry con `press()` sobre mocks. Falta un test de store que verifique que no se llama `sileo.action`, que el layout queda `[s1]` y que el disposer se llama una vez.

6. **Low (test coverage): la task 4.1 promete más de lo que puede testear.** Dice cubrir "`spawn_aux_shell` called with `free`/`x1`/`~`" a nivel de store. Ese `invoke` vive en `showShellInPane`, dentro de `terminalService`, que en los tests de store está mockeado. Habría que extraer un helper puro de argumentos de spawn en `src/lib/shellPane.ts` o quitar la afirmación.

7. **Low (test coverage): "Quake ignores a shell pane exit" queda a medias.** La task 6.1 testea solo un predicado. El scenario afirma que el store sigue sin entrada para `free` y que no se persiste nada. El listener de `quake.ts:165` se puede probar capturando el callback del `listen` mockeado y verificando que no hay `invoke("update_session_env_shells")` (`quake.ts:42`).

8. **Low: riesgo de UX de una decisión ya tomada (no la discuto).** En un shell plano, `Ctrl+W` es "borrar palabra" de readline. Con `keyboard_ownership` por defecto `"nergal"` (`config.ts:29`), el entry `close-tab` (`shortcuts.ts:537`, scope `app`) solo cede al PTY en modo agent. La memoria muscular mata el shell y el proceso que esté corriendo, sin undo. Conviene un paso del walk que lo cubra y una línea en `docs/patterns.md` §1.

9. **Low: escrituras al agente con un shell enfocado.** `sendTemplate` (`CommandPalette.tsx:128`) y `sendToAgent` (`VaultSearchModal.tsx:120`) escriben en `activeSessionId`, que con el shell enfocado es la última sesión. Después llaman `focusActive()`, que enfoca el shell. Es coherente con "writers target the last session pane", pero el texto cae en un pane distinto del que tiene el foco. Ningún paso del walk lo cubre.

VERDICT: REVISE
