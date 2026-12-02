## Review independiente: `sidebar-key-hints` (FRI-649, FRI-650)

La mayoría de los datos del plan coinciden con el código: `hint-bar.tsx:4-27`, `kbd.tsx:73-107`, `keymap.ts:52-59`, `shortcuts.ts:469/813/894` y `TasksIsland.tsx:61,83-93`. Hay dos referencias de línea corridas que no afectan al plan (`isActive` está en `Sidebar.tsx:74-75` y el listener de `d`/`r` en `:91-125`). El helper `chordHintKeys` es correcto: `resolvedShortcutsAtom` (`shortcuts.ts:898-899`) ignora un override vacío, así que el `leader` nunca resuelve a `""`. No hay superficie de seguridad: no se escribe nada al PTY ni se parsea input.

1. **High: el strip se monta en el mousedown y puede tapar la fila que el usuario está clicando.** Corresponde a la decisión "strip placement and height" (implementation.md:18-24) y a la task 2.2.
   - Qué pasa: cualquier mousedown en la sidebar pone la zone en `"sidebar"` (`Sidebar.tsx:195` → `handleSidebarFocus` en `:83`). Con el gate `showSidebarHints(false, "sidebar")`, el `HintBar` se monta antes del mouseup y achica el scroll container (`:209`) desde abajo.
   - Cuándo falla: la lista de sessions desborda, el foco está en la terminal y el usuario clica una de las filas visibles más bajas (unos 40-90 px). El mouseup cae sobre el strip, el `click` se despacha al ancestro común y el handler de la fila no corre (`SessionRow.tsx:150-151`). La session no abre. Lo mismo pasa con los botones de hover Rename/Delete de esas filas.
   - Además, en un clic normal el strip se monta en el mousedown y se desmonta enseguida, porque `handleSessionClick` pasa a `"terminal"` (`Sidebar.tsx:658`). Resultado: un parpadeo de layout en cada clic.
   - No hay precedente: todos los `HintBar` que ya existen se montan según si hay datos, nunca según el foco (`FilesChip.tsx:332`, `StashesChip.tsx:422`, `BranchesChip.tsx:464`).
   - La decisión del usuario fija dónde va el strip, no qué lo dispara. Corrección compatible con esa decisión: que el gate exija foco de teclado, o que no monte mientras haya un botón del mouse presionado (por ejemplo, un flag que se limpie en el `pointerup`). Hace falta un scenario y un test del helper para ese gate.

2. **Medium: la task 2.3 y la mitigación de riesgo "a lo sumo dos líneas en el ancho mínimo" no se pueden cumplir.** Corresponde a implementation.md:46 y tasks.md:2.3.
   - El ancho mínimo de la sidebar expandida es `minSize="6%"` (`Workspace.tsx:369`), unos 80-115 px. Las 5 hints (`↑ ↓ navigate`, `↵ open`, `Ctrl+↵ open beside`, `R rename`, `D delete`) suman unos 370 px más gaps.
   - A 6% el strip ocupa unas 5 líneas (~85 px). A 15% (el default) ocupa 2.
   - En una ventana baja, logo `h-20` (`Sidebar.tsx:205`) + strip de 5 líneas + `TasksIsland` (`max-h-40`) dejan la lista casi sin espacio.
   - Así la task queda sin poder marcarse, y la regla es que no se cierra con tasks abiertas. Hay que definir un criterio cumplible: un ancho umbral, abreviar labels u ocultar labels bajo cierto ancho.

3. **Low: al montar, el strip puede ocultar la fila seleccionada.** Corresponde a tasks.md:4.6.
   - Si el usuario enfoca con `Alt+←` y la fila `data-nav-selected` está en la franja inferior visible, el strip la recorta fuera de vista.
   - `scrollIntoView` solo corre al navegar con flechas (`Sidebar.tsx:127-135`), así que la fila sigue tapada hasta la primera flecha.
   - Además, el walk 4.6 afirma que "the session list does not jump", lo que contradice el shift que la propia decisión admite. Conviene precisar qué se verifica.

4. **Low: la task 3.3 es condicional y menciona un tooltip que no existe.**
   - El botón clear-completed (`TasksIsland.tsx:83-93`) solo tiene `aria-label`, sin `Tooltip`; el patrón con tooltip es el de `ListX` en `:95-113`.
   - "only if it stays one line" no se puede verificar. Hay que decidir: agregar el tooltip o borrar la task.
   - Detalle relacionado: los `Kbd` llevan `aria-label="Shortcut: …"` (`kbd.tsx:102`) y quedan dentro del `<button>` del header (`:67-114`). El nombre accesible del header pasa a incluir "Shortcut: Ctrl+Space Shortcut: T".

5. **Low: el test "The hint list matches the handled keys" no detecta drift real.**
   - Fija la salida del helper contra una constante del propio test. Si `handleSidebarKeyDown` (`Sidebar.tsx:150-191`) o el listener de `d`/`r` (`:94`) cambian, el test sigue verde.
   - Además, `←`/`→` expanden y colapsan workspaces (`:179-184`) y no aparecen en la lista. Es aceptable por scope (el issue nombra 4 acciones), pero la proposal dice "lists the row actions", lo que sugiere una lista completa.
   - La mitigación de implementation.md:47 es cosmética; conviene decirlo así en el plan.

6. **Low: la spec dice `Enter` pero el chip muestra `↵`.** `Kbd` renderiza `enter` como `↵` (`kbd.tsx:28`), así que el chip queda "↵" y "Ctrl+↵". El walk 4.6 y la screenshot check 2.1 deben esperar eso.

7. **Low: falta actualizar la doc de diseño.** `docs/design.md:306-314` documenta `HintBar` como strip "for git panel views", montado según si hay datos. Un uso en la sidebar montado según el foco es una variante nueva, y ninguna task la agrega a §3.4 (regla spec awareness).

VERDICT: REVISE
