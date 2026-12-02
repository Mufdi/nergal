## Review independiente, ronda 2: `sidebar-key-hints` (FRI-649, FRI-650)

**Estado de los hallazgos de la ronda 1**
- **#1 (el strip se monta en el mousedown):** resuelto en esa dirección. El gate `lastInput` del spec y de la task 2.3 evita que el strip se monte cuando se entra con el mouse. Los cambios de zone y de `lastInput` ocurren dentro del mismo evento (`Sidebar.tsx:82-86`, `:195`), así que no hay parpadeo. Sí aparece el problema inverso (ver #1 abajo).
- **#2 (ancho):** resuelto con la regla 200/120 px. Sigue mal el texto de la decisión (ver #5).
- **#3 (`scrollIntoView` al montar):** resuelto con la task 2.5. Falta precisar el alcance (ver #4).
- **#4 (task de tooltip y nombre accesible):** resuelto. Se borró la task condicional y la 3.3 agrega `aria-hidden`.
- **#5 (test cosmético):** resuelto. implementation.md ya lo declara cosmético y explica por qué `←`/`→` quedan fuera.
- **#6 (`↵`):** resuelto en el spec y en el walk 4.6.
- **#7 (design.md):** resuelto con la task 4.4b.

Datos que verifiqué y coinciden con el código:
- `hint-bar.tsx:4-27`, `kbd.tsx:26-38` y `:73-107`
- `keymap.ts:47-59`
- `shortcuts.ts:469`, `:813` y `:894-901` (un override vacío se ignora, así que `leader` nunca resuelve a `""`)
- `Workspace.tsx:369`
- `TasksIsland.tsx:61` y `:83-93`

### Hallazgos

1. **Medium: el strip se desmonta en el mousedown y puede hacer perder el clic sobre la fila.** Corresponde a la decisión "strip placement and height" (implementation.md), a la task 2.3 y al scenario "A mouse press does not mount the strip".
   - Cuándo pasa: el strip está visible porque el usuario navegó con el teclado. La lista desborda y está scrolleada al fondo, que es lo normal después de bajar con `ArrowDown` (`updateSidebarSelection` → `scrollIntoView` en `Sidebar.tsx:132`) o después del scroll al montar de la task 2.5. El usuario presiona el mouse sobre una fila.
   - Qué pasa: el mousedown pone `lastInput = "pointer"` y el strip se desmonta en ese mismo evento. El contenedor `flex-1 overflow-y-auto` (`Sidebar.tsx:209`) crece entre 40 y 68 px. Como `scrollTop` estaba al máximo, el navegador lo recorta al nuevo máximo y el contenido baja esa misma distancia.
   - Resultado: el mouseup cae sobre otra fila, el `click` se despacha al ancestro común y ni `handleSessionClick` ni los botones de hover Rename/Delete (`SessionRow.tsx:280`, `:295`) se ejecutan. La session no abre. Es el mismo problema de la ronda 1, en dirección contraria.
   - Corrección: en `handleSidebarFocus`, poner `"pointer"` solo si la zone no era `"sidebar"`, que es la entrada con mouse y donde el strip nunca se monta. Si el strip ya está visible, diferir el ocultado a `pointerup` o `click`. Conviene un scenario que lo cubra y, mejor aún, un helper puro de transición (ver #6).

2. **Medium: los chips de FRI-650 pueden empujar fuera de vista los botones existentes del header de Tasks.** Corresponde a la task 3.2 y al requirement "The Tasks header shows the clear-completed shortcut".
   - Por qué pasa: el header es un `<button className="flex w-full ...">` sin `min-w-0` ni `truncate` en sus hijos (`TasksIsland.tsx:67-114`), y la isla tiene `overflow-hidden` (`:65`). Los ítems no pueden achicarse por debajo de su ancho mínimo de contenido.
   - Cuánto suma: con `Kbd size="sm"` (`text-[9px]` monoespaciada), `Ctrl+Space` mide unos 64 px y `T` unos 16 px. El header pasa de unos 140 px de ancho mínimo a unos 230 px.
   - Resultado: con anchos de sidebar realistas, el ícono de clear-completed y el botón de delete-all (`:95-113`, el que queda más a la derecha) quedan recortados y no se pueden clicar. Ejemplos: el default de 15% en una ventana de 1366-1536 px CSS, o cualquier sidebar angostada a menos de unos 230 px (el mínimo es `minSize="6%"`, `Workspace.tsx:369`).
   - El strip tiene regla de ancho, pero estos chips no tienen ninguna. Corrección: ocultar los chips bajo un umbral, por ejemplo con un container query de Tailwind 4 en la isla (`@container` + `@[240px]:inline-flex`) o reusando el ancho medido. Hace falta un scenario del umbral.

3. **Low: el `ResizeObserver` de la task 2.4 se rompe si la sidebar se colapsa y se vuelve a expandir.** La card de workspaces solo existe en la rama `!collapsed` (`Sidebar.tsx:196-215`): se desmonta al colapsar y se monta de nuevo al expandir.
   - Si el observer se engancha con `useEffect(..., [])` sobre un ref, queda observando el nodo viejo, o `null` si la app arranca con la sidebar colapsada. En ese caso el ancho se queda en el valor inicial y, si es 0, el modo queda en `"hidden"` para siempre.
   - Corrección: la task debe pedir un callback ref, o un effect que dependa de `collapsed`.

4. **Low: la task 2.5 no define a qué elemento se aplica el scroll.** `data-nav-selected` es el cursor de navegación de lista en varios panels (ver la convención de UI en `docs/patterns.md`).
   - Un `document.querySelector("[data-nav-selected='true']")` sin alcance puede scrollear una fila de otro panel. La consulta debe limitarse a `[data-focus-zone='sidebar']`, como ya hacen `Sidebar.tsx:108-109` y `:510-513`.
   - Conviene usar `useLayoutEffect` para que el scroll corra antes del paint.

5. **Low: el estado inicial de `lastInput` y la altura del strip están mal especificados.**
   - (a) Estado inicial: `Workspace.tsx:237-249` pone la zone en `"sidebar"` en cada arranque. Si `lastInput` arranca en `"keyboard"`, el strip aparece en cada launch sin que el usuario haya tocado una tecla. Eso contradice el título del requirement ("after keyboard use"). Hay que fijar el valor inicial en el spec, sea cual sea la decisión.
   - (b) Altura: la decisión dice que el strip "shrinks the list by one or two lines". En modo `"full"` el contenido mide unos 400 px (5 hints con labels, más gaps y `px-3`). A 200-260 px envuelve en 2 o 3 líneas, unos 68 px. Hay que corregir el texto para que el walk 4.6 no espere algo falso.

6. **Low: la lógica que transiciona `lastInput` no tiene test.** El scenario "A key press in the zone shows the strip" afirma en su THEN que "the last input becomes `keyboard`". El test de la task 1.1 solo puede verificar `sidebarHintMode(...)`, porque vitest corre sin jsdom.
   - Esa lógica es la que sostiene la feature: sin el reset al salir de la zone, después de un clic una entrada con `Alt+←` nunca mostraría el strip. También es la que hay que corregir por #1.
   - Corrección: extraer un helper puro, por ejemplo `nextLastInput(prev, event, zoneWasSidebar, stripVisible)`, y testearlo junto a los demás.
   - Detalle menor: el listener global en captura de `d`/`r` hace `stopPropagation` (`Sidebar.tsx:119-120`), así que esas teclas nunca llegan a `onKeyDown` y no pasan `lastInput` a `"keyboard"`. Si no se cubren, el spec debería decir "arrow/Enter key press".

VERDICT: REVISE
