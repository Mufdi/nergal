# Revisión independiente, ronda 3: `free-shell-pane` (FRI-644)

Veredicto: REVISE. De los 9 hallazgos de la ronda 2, se cerraron 8 y uno quedó a medias. Las ediciones metieron dos contradicciones nuevas (hallazgos 1 y 2), y cada una puede volver un bug.

## Estado de los hallazgos de la ronda 2

| R2 | Estado | Evidencia |
|---|---|---|
| 1. Foco perdido al cerrar un shell enfocado | ✅ Resuelto | D15, task 4.3a, walk 9.13. Sigue el mismo patrón que `closeFocusedPane` (`shortcuts.ts:360-364`) |
| 2. Foco al rellenar con `reopenPaneAt(focus:false)` | ✅ Resuelto | D11, `implementation.md:72`, y el scenario "Undo of a close fills the empty session pane" ahora fija `focusedIndex` 1 |
| 3. `Ctrl+W` desde el sidebar mataba el shell | ✅ Resuelto | D9 limita la rama a la zona `terminal`. Agrega el scenario "Ctrl+W in the sidebar zone keeps closing the session" y el walk 9.14 |
| 4. Dos regímenes en la collapse key | ⚠️ Resuelto en D10, pero `implementation.md` se contradice | Ver hallazgo 2 |
| 5. PTY huérfano si se cierra durante el spawn | ⚠️ Resuelto en intención, con la ubicación ambigua | Ver hallazgo 3 |
| 6. Tests de consumers y del kill | ✅ Resuelto | Tasks 2.3b y 4.3a. El `invoke("kill_aux_shell")` vive en el disposer de `shellPanes.ts` |
| 7. Redacción del spec | ✅ Casi resuelto | La frase normativa subió al párrafo (`spec.md:168`) y el calificador "while a shell pane survives" está (`spec.md:329`). Quedan los warnings (hallazgo 5) |
| 8. Un shell antes del restore pisaba el layout guardado | ⚠️ D17 lo resuelve, pero la task 3.1 lo contradice | Ver hallazgo 1 |
| 9. Nits | ✅ Resueltos | 1.2 nombra `freeShellSpawnArgs`; `focusedShellId` aparece en `implementation.md:74`; el diagrama ya no nombra `moveSessionToTab`; el walk quedó ordenado; 7.4 nombra §1.8 |

Revisé de nuevo lo que sostiene el plan y se confirma:
- **Scenarios de las requirements MODIFIED.** Las seis conservan todos los scenarios del spec principal. Lo comparé con un script y no falta ninguno.
- **Ruteo de input al PTY.** `terminal_paste`, `sendSpecialKeyToActive` y `leader .` raw usan `entry.sessionId` o `activeEntry` (`terminalService.ts:839`, `:1313`), así que caen en la key del pane una vez que se aplica `focusedPaneKey`. `Sidebar.tsx:259` escribe a un session id explícito.
- **Rust.** Trata los ids con `::` como aux en paste, submit e input (`pty.rs:2515`, `:2639`, `:2659`, `:2728`). No hace falta cambio en Rust.
- **Escrituras `null` a `activeSessionIdAtom` con `[s1, shell]`.** Están en `git.ts:376`, `pendingDeletes.ts:155,260` y el soft close. Todas corren después de `removeSessions`, que ya dejó el pane vacío. Que `null` no haga nada con 2 panes no rompe ninguna.

## Hallazgos

1. **Medium: la task 3.1 contradice D17 y reabre el bug 8 de la ronda 2.**
   - `tasks.md:17` pide testear que "`isStartState` is false with a shell pane".
   - Lo contrario está fijado en tres lugares: D17 (`design.md:144`), la task 2.1 ("A start state with a shell pane", `isStartState` true) y el scenario "A start state with a shell pane" (`spec.md:361-364`).
   - Con test-first, quien siga 3.1 escribe un Red que obliga al comportamiento viejo. Eso trae de vuelta el caso en que `Alt+}` en el arranque salta el restore (`stores/layoutPersistence.ts:135-137`) y el save posterior guarda `panes: []` encima del layout guardado.
   - **Arreglo:** cambiar 3.1 a "`isStartState` is true for `[empty, shell:x1]` with no tabs, and false for `[s1, shell:x1]`".

2. **Medium-low: `implementation.md` se contradice sobre `collapseCarry`.**
   - `implementation.md:75` dice que `collapseCarry` y la collapse key usan `sessionPaneCount`.
   - `implementation.md:81` dice lo contrario: "Leave `collapseCarry`, … as they are. They count all panes by design (design D10)".
   - D10 (`design.md:104`) solo funciona si el carry también cuenta panes de sesión: "no carry is needed for shells".
   - **Caso concreto si se sigue la línea 81.** `collapseCarry` sigue contando con `panes.length` (`paneLayout.ts:235-242`) y la key de `Workspace.tsx:91` pasa a `sessionPaneCount`:
     1. Con `[s1]` y el panel colapsado, el usuario abre un shell. El carry 1→2 copia `map[s1]` (colapsado) a `__panes__`.
     2. Con el shell abierto, expande el panel. Se guarda en la key `s1`, porque solo hay una sesión en panes.
     3. Cierra el shell. El carry 2→1 escribe `map[s1] = map[__panes__]`, que vale colapsado.
     4. El panel se colapsa solo al cerrar el shell, y el gesto del paso 2 se pierde.
   - **Arreglo:** que `collapseCarry` compare `sessionPaneCount(prev)` con `sessionPaneCount(next)`, y sacarlo de la lista de la línea 81. El test de 2.1 ("the collapse carry keeps its key when a shell opens or closes") debe afirmar que el carry da `null` al abrir y al cerrar un shell.

3. **Low-medium: D16 no dice dónde va el chequeo, y en el lugar literal no limpia la entry.**
   - `design.md:140` y `implementation.md:96` dicen "In the spawn `.then`". El `invoke("spawn_aux_shell")` vive dentro del closure `spawn`, y `showTerminal` lo espera en `await spawn(...)`. Ese await corre antes de `sendResize`, del loop de `terminal_attach` y de `entries.set(key, entry)` (`terminalService.ts:710`).
   - Si el chequeo va en ese `.then`, el kill funciona, pero `dropShellEntry` no hace nada: retorna porque la entry todavía no existe (`terminalService.ts:777`).
   - Después, `showTerminal` sigue: reintenta `terminal_attach` hasta 20 veces (`ATTACH_ATTEMPTS`, `terminalService.ts:49`), escribe un `console.error` y guarda la entry oculta con listeners vivos. Eso contradice el spec: "SHALL leave no PTY and no terminal behind" (`spec.md:288`).
   - **Arreglo:** hacer el chequeo después de `await showTerminal(...)` en `showShellInPane`. `runGatedSpawn` nunca rechaza (`gatedSpawn.ts:52-57`), así que en ese punto la entry ya está en `entries` y tanto el kill como el drop funcionan.

4. **Low: el restore mata en silencio un shell abierto antes del restore.**
   - Con D17, `[empty, shell]` cuenta como estado inicial y el restore corre. Si el plan restaura panes, `set(replaceLayoutAction, next)` (`stores/layoutPersistence.ts:154`) pasa por `commitLayout`. `removedShellIds` incluye el shell, y el disposer lo mata.
   - Si el plan no tiene panes (`next` null), el shell sobrevive. El comportamiento depende del layout guardado y ningún artefacto lo dice.
   - La ventana es corta. Alcanza con nombrarlo en Risks de `design.md` o en D17, o con conservar los shell panes al final de `restoredLayout`.

5. **Low (spec): siguen los tres warnings de `openspec validate`.**
   - Las tres requirements ADDED pasan los 500 caracteres. `openspec validate free-shell-pane --strict` falla por esos warnings. Es el tercer punto del hallazgo 7 de la ronda 2 y no se tocó.
   - "Shell panes stay out of session flows" (`spec.md:329`) mezcla seis reglas distintas: activation, `Ctrl+Tab`, marker, close shortcuts, removal y start state. Dividirla también simplifica el mapeo de scenario a test.

6. **Nit: el Impact de `proposal.md:33-40` quedó desactualizado.**
   - **Archivos que faltan.** No lista los consumers de D10: `SessionMenu.tsx`, `SessionRow.tsx`, `sessionPlacement.ts`, `git.ts`, `sessionTabs.ts`, `pendingDeletes.ts`, `Workspace.tsx` y `panesLayoutRule.ts`. Tampoco lista el módulo nuevo `src/stores/shellPanes.ts`.
   - **Contradicción.** El proposal le asigna "guards" a `src/stores/workspace.ts`, mientras `implementation.md:50` dice "no code change expected".

7. **Nit: D6 y el hecho de `implementation.md:17` asumen un único camino de escritura, y hay otro.**
   - El writer de `activeSessionIdAtom` escribe `paneLayoutAtom` directo (`workspace.ts:96`) y se salta `commitLayout`, o sea el teardown y el carry.
   - Hoy es seguro, porque `activateSession` nunca saca un pane. Un test barato en 2.1 que verifique que `activateSession` conserva los `shellId` (en las ramas de shell enfocado, sesión existente y `null`) protege la invariante que D6 da por hecha.

VERDICT: REVISE
