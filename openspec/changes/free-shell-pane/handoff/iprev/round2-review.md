# Revisión independiente, ronda 2: `free-shell-pane` (FRI-644)

## Estado de los hallazgos de la ronda 1

| R1 | Estado | Evidencia |
|---|---|---|
| 1. Consumers de "multi-pane" | ✅ Resuelto | Tabla D10 y task 2.3a. Los siete call sites existen: `SessionMenu.tsx:37`, `SessionRow.tsx:105`, `sessionPlacement.ts:50`, `git.ts:334`, `sessionTabs.ts:105`, `pendingDeletes.ts:108`, `Workspace.tsx:185`. Recorrí `[s1, shell]` en soft close, undo, delete con grace y git cleanup: todos caen en la rama de un pane y terminan en `[sX, shell]` |
| 2. Spec delta contradictorio | ✅ Casi resuelto | Las tres requirements ahora son MODIFIED. Quedan dos detalles de redacción (hallazgo 7) |
| 3. `lastSessionPaneId` se perdía | ✅ Resuelto en el plan | D11 e `implementation.md:75`. Los tres helpers (`paneLayout.ts:83`, `:110-114`, `:153`) se reconstruyen con spread |
| 4. Contradicción en `removeSessions` | ✅ Resuelto | D12. `paneLayout.test.ts:179-183` queda verde |
| 5. Tests de `leader w` y `Ctrl+W` | ✅ Resuelto | Task 7.1 usa `press()`, como `paneShortcuts.test.ts:50` |
| 6. Argumentos del spawn | ✅ Resuelto | Se agrega `freeShellSpawnArgs`. El kill queda sin testear (hallazgo 6) |
| 7. Exit del shell en quake | ✅ Resuelto | Task 6.1 captura el callback del `listen` mockeado |
| 8. Riesgo de `Ctrl+W` en el shell | ✅ Resuelto | D13, walk 9.11 y la línea en `docs/patterns.md` |
| 9. Writers al agente | ✅ Resuelto | D14 y walk 9.12 |

Revisé otra vez el lado Rust: no hace falta cambiarlo.
- `shell_cwd` `~` se expande a una ruta absoluta, así que `cwd` y `base_dir` en null dan igual (`pty.rs:2015-2033`).
- Cuando el shell muere solo, `shell:exited` se emite únicamente si el term id sigue registrado (`pty.rs:1377-1389`). Entonces cerrar con kill antes no produce un exit doble.
- El listener de `shell:command` en quake no hace nada para `free`, porque `quakeShellsAtom["free"]` nunca existe (`quake.ts:178-179`).
- El ruteo del input al PTY por `focusedCenterKey` y `paneKeys` está bien. No encontré escritura al PTY equivocado.

## Hallazgos

1. **Medium: el foco de teclado se pierde cuando se cierra el shell pane enfocado** (por `exit`, `Ctrl+W` o `leader w`). Afecta a `implementation.md` § "Quake and shortcuts" (`closeShellPaneAction` "and return") y al listener de `shellPanes.ts`.
   - El disposer llama `dropShellEntry`, que hace `entry.container.remove()` de forma síncrona (`terminalService.ts:781`). Con eso se va el textarea que tenía el foco del DOM y el foco pasa a `<body>`.
   - Nada lo devuelve:
     - `TerminalManager` solo llama `focusActive()` cuando cambia `focusZoneAtom` (`TerminalManager.tsx:99-103`), y la zona sigue en `"terminal"`.
     - El efecto de cambio de sesión de `Workspace` (`Workspace.tsx:136-176`) no corre, porque `activeSessionIdAtom` suele quedar igual: la última sesión no cambió.
   - Solo `leader u` vuelve a enfocar (`closeFocusedPane`, `shortcuts.ts:364`).
   - Caso típico: el usuario escribe `exit` en el shell y luego sigue escribiendo. Las teclas no llegan a ningún pane hasta que hace click.
   - Arreglo: después de `closeShellPaneAction`, cuando el pane cerrado estaba enfocado y la zona es `terminal`, llamar `terminalService.focusActive()`. Agregar un paso al walk 9.8.

2. **Medium-low: el plan se contradice sobre el foco al rellenar con `reopenPaneAt(focus: false)`.**
   - `implementation.md:72` dice, para `openPaneBeside` y `reopenPaneAt`: "After the fill, focus that pane".
   - D11 dice lo contrario: "The shell focus stays untouched when `reopenPaneAt` runs with `focus` false". El spec agrega "A reopen with `focus` false SHALL keep the last focused session pane while a shell pane is focused" (`spec.md:224`).
   - Caso: `[s1, s2, shell]` con el shell enfocado. Se hace soft close de `s2`, luego delete de `s1` (queda `[empty, shell]`) y luego undo de `s2`. Según qué texto siga quien implemente, el foco se queda en el shell o salta al pane de sesión.
   - El scenario "Undo of a close fills the empty session pane" no fija el foco, así que ningún test atrapa la diferencia.
   - Arreglo: limitar "focus that pane" a `openPaneBeside`, y a `reopenPaneAt` solo cuando `focus` es true. Agregar ese assert al test de 2.1.

3. **Low-medium: con el sidebar enfocado, `Ctrl+W` mata el shell.**
   - `closeCurrentTab` solo exceptúa la zona `panel` (`shortcuts.ts:426-448`), y el plan pone la rama del shell en el camino común.
   - Caso: el shell pane es el pane enfocado del layout y el usuario está en el sidebar con una sesión seleccionada. `Ctrl+W` ahí hoy cierra la sesión activa, con undo. Con el plan mata el shell y el proceso que corre, sin undo, desde una zona donde el usuario no está mirando el shell.
   - La decisión "Ctrl+W closes the focused shell pane" se pensó con el foco dentro del shell. Gatear la rama del shell con `focusZoneAtom === "terminal"` la respeta y evita el caso. `leader w` merece el mismo gate.

4. **Low-medium: D10 mezcla dos regímenes para el right panel.**
   - Con `[s1, shell]`:
     - la collapse key es `PANES_PANEL_KEY`, porque cuenta todos los panes (`Workspace.tsx:91`, `panesLayoutRule.ts:4`);
     - pero el preset se aplica en cada cambio de sesión, porque usa `sessionPaneCount`.
   - El preset toma `rightCollapsedMap[activeSessionId]` como override (`Workspace.tsx:193-196`), mientras los gestos del usuario se guardan en la key de panes (`Workspace.tsx:421-422`).
   - Efecto: si el usuario colapsa el panel con el shell abierto y hace `Ctrl+Tab` a `s2` y vuelta a `s1`, recupera un estado viejo de `s1` y no el gesto que acaba de hacer.
   - Más simple y coherente: calcular la collapse key con `sessionPaneCount` también. Así la key no cambia al abrir o cerrar un shell y no hace falta carry para shells.

5. **Low: un cierre durante el spawn deja un PTY huérfano.**
   - Si el shell pane se cierra mientras `spawn_aux_shell` sigue en curso (`showTerminal` espera `waitForLayout` y `waitForConfig`, `terminalService.ts:549-550`), el disposer llega antes que todo:
     - `kill_aux_shell` corre antes de la reserva en `session_ptys` (`pty.rs:2047-2053`);
     - `dropShellEntry` corre antes de `entries.set` (`terminalService.ts:710`).
   - Cuando el spawn termina, el PTY queda vivo y la entry oculta, y nada los mata.
   - Se dispara con `Alt+}` seguido enseguida de `leader u`. Arreglo barato: en el `.then` del spawn de `showShellInPane`, si `parseFreeShellKey` ya no aparece en `paneKeys`, llamar `kill_aux_shell` y `dropShellEntry`. También vale nombrarlo como riesgo aceptado.

6. **Low (test coverage): hay consumers y el kill que ningún test cubre.**
   - **Consumers de D10.** La task 2.1 solo verifica que `sessionPaneCount` dé 1 o 2. No hay test de las ramas cambiadas en:
     - `git.ts:334` (el scenario "Cleanup beside a shell acts as with one pane", con `[s4, shell]` y la copy de un pane);
     - `sessionTabs.ts:105` (soft close y undo con `[s1, shell]`);
     - `pendingDeletes.ts:108`.

     Los harnesses de store ya existen (`gitCleanupPanes.test.ts`, `sessionTabs.test.ts`, `pendingDeletesPanes.test.ts`). Basta un caso por consumer.
   - **El kill.** Tres scenarios afirman `kill_aux_shell` con `free`/`x1`. Pero el `invoke` vive en `terminalService.disposeShellPane`, que está mockeado. Los tests de 4.1 y 7.1 solo verifican que se llamó al disposer. Conviene mover el `invoke("kill_aux_shell")` al disposer de `shellPanes.ts` (el store mockea `invoke`) y dejar en el service solo `dropShellEntry`.

7. **Low (spec): redacción del delta.**
   - **Texto fuera de lugar.** La frase normativa "Shell panes SHALL NOT count as session panes in these rules…" (`spec.md:224`) quedó después de los scenarios de "A closed or deleted session leaves its pane". Hay que subirla al párrafo de la requirement.
   - **Falta un calificador.** En "Shell panes stay out of session flows", la frase "When a removal leaves no session pane, the first removed session pane SHALL stay as an empty pane" no dice "when a shell pane survives". Sin eso contradice D12: sin shell, el resultado es un pane id nuevo.
   - **Warnings.** `openspec validate` da tres warnings de requirement de más de 500 caracteres (las tres ADDED).

8. **Low: abrir un shell antes de que termine el restore pisa el layout guardado.**
   - El spec exige que `isStartState` sea false con un shell. Si el usuario aprieta `Alt+}` en el arranque, antes de que `restoreSessionLayoutAction` corra, pasa esto:
     - el restore se salta (`stores/layoutPersistence.ts:135-137`);
     - se agenda un save;
     - el save guarda `panes: []` encima del layout guardado.
   - Las sesiones no se pierden, pero sí el layout guardado. La ventana es corta (un `invoke` después de cargar los workspaces). Alcanza con documentarlo como riesgo o hacer que `isStartState` ignore los shell panes.

9. **Nit:**
   - La task 1.2 no menciona `freeShellSpawnArgs`, aunque 1.1 lo testea.
   - `focusedShellId` aparece en `implementation.md:102` y en la task 7.1, pero no está en la lista de helpers de `paneLayout.ts`.
   - El diagrama de lifecycle dice que `moveSessionToTab` cierra un shell, y no puede.
   - El walk está desordenado: 9.10 aparece después de 9.12.
   - `docs/patterns.md:169` (§1.8, "Special-cased shortcuts") también debería nombrar `Alt+}`.
   - No se define el `focusedIndex` de la rama "keep first removed pane" de `removeSessions` cuando el pane enfocado era otro pane removido.

VERDICT: REVISE
