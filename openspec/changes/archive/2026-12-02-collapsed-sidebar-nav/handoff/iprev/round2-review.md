**Review round 2: `collapsed-sidebar-nav` (FRI-645)**

## Estado de los hallazgos del round 1

| # r1 | Estado | Evidencia |
|---|---|---|
| 1 (jump marca una fila oculta) | ✅ Resuelto | Decision 1 elimina la copia oculta (`Sidebar.tsx:218-223`). Decision 4 agrega el branch colapsado. |
| 2 (cursor invisible) | ✅ Resuelto en lo pedido, pero introduce el hallazgo 1 de abajo | Decision 8 agrega el ring y el label. |
| 3 (lista de queries incompleta) | ✅ Ya no aplica | Sin copia oculta, todas las queries (`Sidebar.tsx:99,109,157,186`, `Workspace.tsx:244`, `useKeyboardShortcuts.ts:297`) ven solo la lista visible. |
| 4 (scenarios sin test) | ✅ Resuelto | Tasks 1.1 y 4.4-4.8 cubren cada scenario. |
| 5 (separator de 0px) | ✅ Resuelto | `w-full` en Decision 7 y 16px mínimo en el spec. |
| 6 (desync del atom) | ✅ Resuelto | Decision 2 deriva el índice de `data-nav-selected`. |
| 7 (citas) | ✅ Corregidas | |
| 8 (módulo del collector) | ✅ Ya no aplica | |

## Hallazgos nuevos

1. **high: el label del cursor queda dibujado encima del terminal después de salir del sidebar.** Afecta a design.md Decision 8, al requirement del spec "The collapsed cursor is visible and named" y a task 3.5.
   - **Qué pasa:** `data-nav-selected` sigue en el elemento cuando el foco se va. Nadie lo limpia al abrir una sesión: el open path solo cambia el zone y llama a `focusActive()` (`Sidebar.tsx:658-659`). `focusZone("sidebar")` marca el primer item cada vez que se entra a la zona (`src/stores/shortcuts.ts:239,242`). El propio CSS ya documenta que el atributo persiste (`src/styles/globals.css:1042-1047`). Por eso esa regla se limita con `[data-focus-zone='sidebar']:focus-within`. La regla del label de Decision 8 solo exige `[data-nav-selected="true"]`.
   - **Resultado en uso normal:** se colapsa el sidebar, se navega con las flechas y se abre una sesión con Enter. El `::after` "alpha · fix login" queda pintado a la derecha de la columna de 32px, encima del borde izquierdo del terminal, hasta que el sidebar se remonte. Pasa lo mismo cada vez que se entra a la zona y se sale. Esto también contradice el texto del spec: "The label SHALL show only while the cursor is on that icon".
   - **Fix:** limitar la regla del label con `[data-focus-zone='sidebar']:focus-within [data-nav-selected="true"]::after`, igual que en `globals.css:1045`. Hay que decidir si el ring sigue la misma regla. Agregar un scenario al spec ("Leaving the sidebar hides the label") y un paso al walk 4.6 (Enter sobre un icon: el label desaparece y el terminal queda limpio).

2. **medium: el riesgo real del label es que quede debajo del terminal, no que se recorte.** Afecta a design.md Risks y Decision 8, y a implementation.md "Per-phase risk".
   - Ningún ancestro recorta en X entre el icon y el panel central. `ResizablePanel` y `ResizablePanelGroup` fuerzan `overflow: visible` (`src/components/ui/resizable.tsx:26,36`), y ese valor pisa al `overflow: auto` interno de la librería (`node_modules/react-resizable-panels/dist/react-resizable-panels.js:2020`). El `overflow-hidden` de `Workspace.tsx:358` envuelve a los dos paneles, así que tampoco recorta.
   - El problema es el orden de pintado. El label sale del panel del sidebar y cae sobre el panel central, que viene después en el DOM (`Workspace.tsx:383`). Si el label no tiene `position: absolute` y un `z-index` explícito, cualquier descendiente posicionado del terminal se pinta encima.
   - **Fix:** fijar `position: absolute` en el pseudo-element, `position: relative` en el icon y un `z-index` en la regla. Corregir el texto del riesgo. El fallback (portal vía tooltip) puede quedar como está.

3. **low: Enter abre el icon que tiene el foco del DOM, no el resaltado, si esos dos difieren.** Afecta a design.md Decision 3 y a implementation.md "Per-phase risk" (el último bullet solo dice "verify in the walk").
   - Los icons colapsados son `<button>` (`TooltipTrigger` sin `render`, `Sidebar.tsx:313`). El guard `target?.closest('button, …')` (`Sidebar.tsx:146`) corta el Enter cuando el target es un botón.
   - Si el foco quedó en un icon (un Ctrl+click que devolvió `"no-room"` en `Sidebar.tsx:320`, o el foco devuelto al trigger al cerrar el rename), el handler de la zona ignora Enter. La activación nativa del `<button>` hace click en ese icon, no en el que tiene el cursor.
   - **Fix:** renderizar el icon como `render={<div role="button" tabIndex={-1} …/>}`, igual que `SessionRow.tsx:144-147`. La alternativa es documentar el caso y aceptarlo.

4. **low: Decision 2 afirma algo falso sobre el atom.** Dice "The atom is still written after each move, because `SessionRow` and other code read it". `SessionRow` solo escribe el atom (`SessionRow.tsx:71,81`). El único lector es `Sidebar.tsx:72` (usado en 85 y 170). Con el cambio, el atom queda solo escrito, así que el reset a -1 de task 3.4 y la frase "the cursor index is -1" del scenario "Collapsing resets the cursor" no verifican nada observable. No rompe nada. Conviene corregir el texto y dejar que el scenario verifique solo "no element holds `data-nav-selected`".

5. **low: se pierde el re-fetch de `get_workspaces` en cada toggle y ninguna task lo revisa.** Hoy cada toggle remonta `WorkspacesView` y vuelve a ejecutar `get_workspaces` (`Sidebar.tsx:479-492`). implementation.md pide "check that a second `get_workspaces` is not needed", pero tasks.md no tiene ese paso. Agregar una línea a 4.7: después de un cambio externo (por ejemplo una sesión creada por MCP) el sidebar se actualiza sin hacer toggle. Otra opción es documentar que ese refresco implícito no era intencional.

6. **low: el branch colapsado del jump tiene dos mecanismos para un mismo objetivo.** Decision 4 usa `firstIconOfWorkspace(layout, …)` (el controller tendría que reconstruir el layout) y además agrega `data-icon-workspace-id` "to find the target without index math". Hay que elegir uno. La query debería limitarse a `[data-focus-zone='sidebar']`, como en `Sidebar.tsx:510`, y no a `document`.

## Sin hallazgos en

- **Seguridad:** no hay escrituras nuevas al PTY. `data-cursor-label` llega al CSS vía `attr()`, sin HTML.
- **Rollback:** solo hay cambios de frontend.
- **Modals:** `ProjectPickerModal` y `AgentPickerModal` siguen bajo el guard de dialog (`Sidebar.tsx:143`) donde sea que los monte `Sidebar`.
- **Ctrl+Enter:** funciona por `data-session-id` (`sessionOpenIntent.ts:5`, `useKeyboardShortcuts.ts:297`).
- **Hotkeys d/r con hover sobre un icon:** no hacen nada, porque Rename y Delete viven en el portal del tooltip (`Sidebar.tsx:115-118`).

VERDICT: REVISE
