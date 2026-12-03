La ronda 2 dejó resueltos casi todos sus hallazgos. Pero el cableado nuevo de `keyboard-entry` (task 2.3) introduce dos defectos reales, y los tests no pueden detectarlos.

**Estado de los hallazgos de la ronda 2**
- **#1 (el strip se desmonta en el mousedown): resuelto.** Ahora el strip solo depende de un estado `armed`, que el mouse no cambia. Un mousedown dentro de la zona no cambia la zona (`Sidebar.tsx:82-86`), así que la lista no se mueve bajo el puntero.
- **#2 (chips de Tasks recortan los botones): resuelto.** El variant `@[240px]:` existe en el Tailwind 4 instalado (`node_modules/tailwindcss/dist/chunk-3IR7ZFJX.mjs` registra el variant funcional `"@"`).
- **#3 (`ResizeObserver` con la card desmontada): resuelto** con el callback ref de la task 2.4.
- **#4 (alcance del scroll): resuelto.** La task 2.5 limita el selector a la zona de la sidebar y usa `useLayoutEffect`.
- **#5a (estado inicial): resuelto en el spec, no en el cableado.** Ver #1 abajo.
- **#5b (altura del strip): resuelto.** El texto ahora dice 2-3 líneas.
- **#6 (transición sin test): resuelto a medias.** `nextHintsArmed` es testeable, pero la clasificación de la entrada (teclado o mouse) sigue dentro del componente y sin test. Ahí están #1 y #2.

Verifiqué contra el código, y coinciden:
- `kbd.tsx:26-38` (`enter`→`↵`, flechas→`↑↓`) y `:102`
- `hint-bar.tsx:4-27`
- `keymap.ts:52-59`
- `shortcuts.ts:469`, `:813`, `:894-901`
- `TasksIsland.tsx:61` y `:83-113`

El patrón de leader de `chordHintKeys` es el mismo que ya usan `CommandPalette.tsx:139`, `WhichKeyPopover.tsx:46` y `StatusBar.tsx:243`. No hay superficie de seguridad: nada se escribe al PTY y ningún input se parsea.

### Hallazgos

1. **High: el strip se arma en cada arranque.** Afecta a la task 2.3, al requirement "The armed state SHALL start false at app launch" y al walk 4.6 ("On a fresh launch the strip is hidden").
   - `focusZoneAtom` arranca en `"terminal"` (`shortcuts.ts:67`). En el mount, `Workspace.tsx:237-249` pasa la zona a `"sidebar"` dentro de un `requestAnimationFrame`, sin ningún mousedown.
   - La task 2.3 trata como `keyboard-entry` toda entrada a la zona que no venga precedida por un mousedown. Esta entrada lo es, así que `armed` pasa a true y el strip aparece en cada launch. Es justo lo que el requirement prohíbe.
   - El scenario "The strip is hidden at launch" no lo detecta. Su GIVEN es falso: la app no arranca con la zona en `"sidebar"`. Además solo evalúa `sidebarHintMode(..., false, ...)` con `armed` ya en false, así que el test queda verde con el bug presente.
   - Corrección: inicializar el marcador de entrada no-teclado en true para que la primera entrada (la del launch) no arme. También vale cambiar el criterio a "arma solo una entrada originada por teclado". Hay que corregir el GIVEN del scenario.

2. **Medium: después de un clic dentro de la zona, la siguiente entrada con `Alt+←` ya no arma el strip.** Afecta a la task 2.3.
   - `handleSidebarFocus` corre en cada mousedown de la sidebar (`Sidebar.tsx:195`), también cuando la zona ya es `"sidebar"`. En ese caso marca el ref de "entrada con puntero", pero no hay transición de zona que lo consuma.
   - Flujo realista:
     1. Entrar con `Alt+←` (se arma bien).
     2. Clicar una fila con el mouse: el ref queda marcado, y `handleSessionClick` pasa a `"terminal"` (`Sidebar.tsx:658`), lo que desarma.
     3. Volver con `Alt+←`: el ref sigue marcado, la entrada se clasifica como de puntero y el strip no aparece.
   - Lo mismo pasa con un clic en el header de un workspace o en el fondo de la lista.
   - La task no dice cuándo se limpia el ref. Corrección: marcarlo solo si la zona no era `"sidebar"`, o limpiarlo en cada transición de zona, `zone-left` incluido.

3. **Medium: la lógica que causa #1 y #2 no tiene test.** Afecta a la task 1.1 y a implementation.md § "Invariant".
   - `nextHintsArmed` recibe eventos ya clasificados, y la parte frágil es la clasificación: zona previa, ref de puntero pendiente y primera entrada.
   - Hay que extraerla a un helper puro, por ejemplo `classifySidebarEntry({ prevZone, nextZone, pointerPending, initial })`. Sus scenarios: launch (no arma), entrada con mouse (no arma), `Alt+←` después de un clic dentro de la zona (arma) y jump-to-workspace por teclado (`Sidebar.tsx:504`, arma).
   - Si no se extrae, ni #1 ni #2 tienen un test que falle.

4. **Low: el walk 4.6 espera algo que el código no hace.** El paso "With the strip visible … click a session row; the strip stays and the click opens the session" no se cumple.
   - Abrir la session llama `setFocusZoneDirect("terminal")` (`Sidebar.tsx:658`), y eso dispara `zone-left`: el strip desaparece justo después del clic.
   - Lo que hay que verificar es que el clic no se pierde y que el strip no cambia durante el mousedown. El walk debe decir eso, o hacer la prueba con un clic que no cambie la zona, como expandir o colapsar el header de un workspace.
   - La frase del spec "Pointer events SHALL NOT mount or unmount the strip" también es literalmente falsa en este caso. Debe decir que el puntero no cambia `armed` directamente, y que un cambio de zona causado por un clic sí desarma.

5. **Low: el walk 4.7 no fija un ancho de sidebar ≥ 240 px.** Con el default del 15%, en ventanas de 1366-1536 px la isla de Tasks mide menos de 240 px, así que los chips no se ven por diseño. Quien haga el walk no puede distinguir eso de un bug. Hay que agregar "with the sidebar at least 240 px wide" al walk.

6. **Low: siguen corridas dos referencias de línea en la sección "Verified codebase facts" de implementation.md** (señaladas ya en la ronda 1):
   - `isActive` está en `Sidebar.tsx:74-75`, no en `:68-70`.
   - El listener de `d`/`r` está en `:91-125`, no en `:84-118`.
   - `hint-bar.tsx` va de `:4-27`, no de `:5-31`.

VERDICT: REVISE
