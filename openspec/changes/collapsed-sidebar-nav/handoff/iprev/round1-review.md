## Review: `collapsed-sidebar-nav` (FRI-645)

Hice el review contra el código del worktree. Las decisiones de `interview_answers` las tomo como fijas. El plan resuelve el problema central: los icons pasan a ser nav items, las arrows dejan de actuar sobre la copia oculta y el open path queda unificado. Encontré un hueco real en el invariante del que depende Decision 4, y varios gaps menores.

1. **high: Ctrl+Shift+N con el sidebar colapsado selecciona una fila de la copia oculta, y el plan no lo cubre.** Afecta a design.md Decision 1 y Decision 4, y a tasks 2.1.
   - **Qué pasa:** el effect de jump-to-project vive en el `WorkspacesView` oculto. Hace `document.querySelector('[data-workspace-id=...]')` (`src/components/layout/Sidebar.tsx:511`), que con el sidebar colapsado solo encuentra la fila oculta (`Sidebar.tsx:824`), y le pone `data-nav-selected="true"` directamente (`Sidebar.tsx:515`).
   - **Por qué el collector no lo evita:** el plan pasa la línea 513 por `collectNavItems`, pero eso solo cambia el `items.indexOf(el)` a -1. El atributo igual queda en la fila oculta.
   - **Consecuencias:**
     - `Enter` en `Sidebar.tsx:186` usa `container.querySelector("[data-nav-selected='true']")`. Esa query no está en la lista de 2.1 ni pasa por el collector, así que hace click en la fila oculta y togglea `expandedWorkspaceIdsAtom` y `selectedWorkspaceId` sin nada visible.
     - `d` (fallback de `Sidebar.tsx:108-117`, si no se reescribe bien) abre "Remove workspace?".
   - **Errores del design:** Decision 4 afirma "a hidden row never holds `data-nav-selected`", y eso es falso por este flujo. Decision 1 dice que `inert` bloquea `.click()`, pero `inert` no bloquea `element.click()` ni `dispatchEvent`, que es justo lo que usan las líneas 121, 160 y 189.
   - **Fix:** que el jump colapsado seleccione el primer icon del grupo del workspace (o que no seleccione nada), y que toda lectura de `[data-nav-selected]` en la zona (`Sidebar.tsx:109,157,186`, `src/hooks/useKeyboardShortcuts.ts:297`) se filtre por reachable. Hay que agregar el scenario al spec.

2. **medium: el cursor sobre un icon es casi invisible, y sobre el icon activo se ve más tenue.** Afecta al spec ("supports keyboard navigation") y a design Decision 7.
   - La regla `[data-focus-zone] [data-nav-selected="true"]` (`src/styles/globals.css:1037`) está fuera de cualquier `@layer` (el único `@layer` es `base`, `globals.css:630`). Por eso le gana a la utility `bg-secondary`.
   - Resultado: un icon no activo con cursor se ve igual que el hover (`hover:bg-secondary/50`, aprox.). El icon activo con cursor baja de `bg-secondary` a 60%, o sea que se atenúa.
   - El comentario de la regla dice que el row activo se distingue "via its accent strip". Los icons colapsados (`Sidebar.tsx:324-326`) no tienen ese strip.
   - Además el tooltip con el nombre no aparece con el cursor de teclado. El usuario navega puntos de 16px sin poder saber qué sesión tiene seleccionada.
   - **Fix:** el plan necesita un indicador visual propio para el cursor colapsado (ring inset u otro) y una fila en el walk.

3. **medium: la lista de queries a reenrutar está incompleta y la API del collector no sirve para todas.** Afecta a implementation.md "Other `[data-nav-item]` queries" y a tasks 2.1.
   - Falta `src/components/layout/Workspace.tsx:244`. Hoy es inocuo porque al montar el sidebar arranca expandido (`Workspace.tsx:62`), pero el grep de 5.4 lo va a marcar.
   - `Sidebar.tsx:99` usa `[data-nav-item]:hover` sobre `document`, y `collectNavItems(root)` no acepta un selector adicional.
   - Las queries por `[data-nav-selected]` del hallazgo 1 no figuran en ninguna lista.
   - **Fix:** definir `collectNavItems(root, extraSelector?)` o un `isNavItemReachable` aplicado en cada sitio, y listar explícitamente las queries por `data-nav-selected`.

4. **medium: hay scenarios del spec sin test ni paso de walk.** Afecta a tasks 1.1 y 5.5-5.7.
   - "Ctrl+Enter with no highlighted icon keeps fullscreen": ningún test ni walk lo cubre.
   - "The cursor crosses a separator without stopping on it": no está en 1.1. `moveCursor` no ve separators, así que solo un walk lo verifica, y 5.6 no lo nombra.
   - "Collapsing resets the cursor": 5.7 solo prueba la dirección expand.
   - "Enter on a live session focuses the terminal": sin paso explícito.
   - **Fix:** mapear cada uno a un paso de walk con nombre, o a un test de un helper puro (por ejemplo, que `buildCollapsedLayout` nunca produzca dos separators seguidos ni un separator al final).

5. **low: el separator puede quedar con 0px de ancho.** Afecta a design Decision 7 y tasks 4.2. La columna es `flex flex-col items-center` (`Sidebar.tsx:307`), y un `<div role="separator">` sin ancho explícito colapsa a 0. El hover area quedaría en 0×8px y el tooltip no se podría activar. Hay que especificar el ancho (por ejemplo `w-full` o `w-4`) en el design y en el requirement ("at least 8px tall" no alcanza).

6. **low: la primera ArrowDown después de entrar a la zona parece no hacer nada.** Afecta al spec scenario "ArrowDown starts at the first icon".
   - `focusZone("sidebar")` marca el primer item sin tocar el atom (`src/stores/shortcuts.ts:234-243`), que queda en -1 tras el reset. La primera ArrowDown lleva a 0, que es el mismo icon.
   - Al revés: `handleSidebarFocus` pone el atom en 0 en el mousedown sin marcar nada (`Sidebar.tsx:85`), así que la siguiente ArrowDown salta al segundo icon.
   - Ya pasa en el modo expandido, pero la lista colapsada cambia más seguido (los `completed` desaparecen) y el atom se desincroniza del highlight.
   - **Fix:** que `moveCursor` parta del índice del elemento con `data-nav-selected` dentro de los items alcanzables, no del atom.

7. **low: citas inexactas en el design.**
   - Decision 1 cita `Sidebar.tsx:444-457` como "resume and jump effects", pero el jump está en `494-521`.
   - "That copy must stay mounted" es impreciso: `WorkspacesView` se remonta en cada toggle porque `Sidebar.tsx:210` y `221` son posiciones distintas del árbol. No rompe el plan; conviene no presentarlo como invariante.

8. **low: el collector genérico vive en un módulo con nombre de feature.** `collectNavItems` e `isNavItemReachable` los van a usar `focusZone` y `navigateItems` para todas las zonas (`shortcuts.ts:235,284`), pero viven en `src/lib/collapsedSidebar.ts`. Conviene ponerlos en un módulo de nav genérico.

**Sin hallazgos en:**
- **Seguridad:** no se agregan escrituras al PTY. El rename existente (`Sidebar.tsx:259`) no se toca.
- **Rollback:** es solo frontend y se revierte limpio.
- **`inert` con los modals:** `AgentPickerModal`, `ProjectPickerModal` y `TextInputDialog` usan `DialogPortal` (`src/components/ui/dialog.tsx:18-19,51`), así que `inert` en el wrapper no los afecta.
- **Ctrl+Enter vía `data-session-id`:** funciona como dice Decision 4 en el caso normal.

VERDICT: REVISE
