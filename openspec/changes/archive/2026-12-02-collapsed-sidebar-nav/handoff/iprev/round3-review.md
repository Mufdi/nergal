## Review round 3: `collapsed-sidebar-nav` (FRI-645)

Los 6 hallazgos del round 2 están resueltos. Encontré un hallazgo nuevo que causa la edición: subir el estado de `WorkspacesView` al controller cambia cuánto vive ese estado, y el design dice lo contrario. `openspec validate` pasa (solo con 2 warnings de longitud).

### Estado de los hallazgos del round 2

| # r2 | Estado | Evidencia |
|---|---|---|
| 1 (el label queda sobre el terminal) | ✅ | Decision 8 limita ring y label con `[data-focus-zone='sidebar']:focus-within`, como `globals.css:1045`. Se agregaron el scenario "Leaving the sidebar hides ring and label" y el walk 4.6. |
| 2 (orden de pintado) | ✅ | El label es `position: absolute` con `z-index`. No encontré ancestros que creen stacking context: `.nergal-panel-focus` (`globals.css:707`) solo tiene transition, y `resizable.tsx:26,36` fuerza `overflow: visible`. |
| 3 (Enter sobre el `<button>` con foco) | ✅ | El icon pasa a `div role="button" tabIndex={-1}`, igual que `SessionRow.tsx:146-147`. El guard de `Sidebar.tsx:146` ya no lo salta. |
| 4 (afirmación falsa sobre el atom) | ✅ | Decision 2 está corregida (ver la nota en el hallazgo 6). |
| 5 (se pierde el refetch de `get_workspaces`) | ✅ | El walk 4.8 verifica una sesión creada desde afuera. |
| 6 (dos mecanismos en el jump) | ✅ | Queda una sola query, limitada a la zona del sidebar. |

### Hallazgos nuevos

1. **medium: con el controller, el input de nueva sesión sobrevive al toggle y al expandir le quita el foco al terminal.** Afecta a design.md Risks (bullet 4), Decision 1 y task 2.2.
   - **Hoy:** el `WorkspacesView` oculto (`Sidebar.tsx:218-223`) y el visible (`Sidebar.tsx:210`) ocupan posiciones distintas del árbol. Cada toggle desmonta uno y monta el otro, así que `addingSessionFor` y `newSessionName` (`Sidebar.tsx:408-409`) vuelven a `null` y `""` al expandir.
   - **Con el plan:** esos dos estados viven en `useSidebarController`, dentro de `Sidebar`, que siempre está montado. Al expandir, la fila monta de nuevo el `<input autoFocus>` (`Sidebar.tsx:941-953`), que no tiene `onBlur` para cerrarse.
   - **Caso realista:** con una sola workspace y el sidebar colapsado, el usuario aprieta el shortcut de nueva sesión. La señal pone `addingSessionFor` (`Sidebar.tsx:462`) y no se ve nada. Más tarde expande el sidebar desde el terminal: el input aparece y se queda con el foco. Lo que el usuario escribe para el PTY va al input, y con un Enter se llama a `handleCreateSession` (`Sidebar.tsx:948`). Pasa lo mismo con `ProjectPickerModal.onPick` (`Sidebar.tsx:996-1003`): mientras está colapsado, su `setTimeout` de foco no encuentra el input.
   - **Error del design:** el Risk "This matches today, where the input sits in the hidden copy" es falso después del cambio.
   - **Fix:** hay que decidir explícitamente entre dos opciones.
     - (a) Limpiar `addingSessionFor` y `newSessionName` en el mismo effect de `collapsed` que resetea el atom.
     - (b) Conservarlos a propósito, porque eso cumple "A press made while the sidebar is collapsed SHALL act once, when the sidebar expands" (`openspec/specs/keyboard-shortcuts/spec.md:382`). En ese caso hay que agregar un scenario y un paso al walk.

2. **low: el cambio altera el ciclo de vida que describe el requirement "One-shot shortcut signals", pero `keyboard-shortcuts` no aparece en el plan.** Afecta a proposal.md Capabilities e Impact.
   - El requirement (`keyboard-shortcuts/spec.md:382`) habla de "A component that unmounts and mounts again" y de "act once, when the sidebar expands". Con el cambio, el consumidor ya no se remonta en cada toggle, y add-workspace actúa en el momento aunque el sidebar esté colapsado.
   - Los scenarios siguen valiendo: no reabrir el folder picker (387-390), no repetir el jump (392-395) y actuar una vez (399-402). Pero ningún paso del walk los vuelve a probar.
   - **Fix:** sumar esos 3 scenarios al walk 4.7/4.8, y cerrar el hallazgo 1 de forma coherente con la frase de la línea 382 (o modificar esa frase con un delta).

3. **low: `interview_answers.cursor_indicator` contradice al design.** El valor dice "ring inset via data-[nav-selected=true] variant". Una variante de Tailwind no queda limitada por `:focus-within`, así que el ring seguiría visible después de salir del sidebar, que es justo el bug del round 2 #1. Decision 8 y `label_scope` dicen `globals.css` con scope. Hay que alinear el texto de `.work-modules.json` para que quien implemente no siga el camino viejo.

4. **low: un scenario no tiene ni test ni walk.** "Jump to a workspace with no icon selects nothing" (spec, requirement "Project jump works in the collapsed sidebar") no tiene test: Decision 4 descarta un helper puro a propósito. El walk 4.8 solo prueba un destino que sí tiene icons. Hay que agregar ese caso al walk 4.8.

5. **low: task 2.2 está incompleta respecto del design.** Omite `newSessionName`, `handleCreateSession`, `handleAddWorkspace` y el wrapper `setExpandedIds` (`Sidebar.tsx:402-407`), que el design (Decision 1) e implementation.md sí listan. `handleCreateSession` lee `newSessionName` (`Sidebar.tsx:700`) y el input de la fila lo escribe (`Sidebar.tsx:945-949`), así que los dos tienen que moverse juntos y bajar como props.

6. **low: algunas citas y redacciones quedaron mal.**
   - implementation.md dice que `Workspace.tsx:364` monta `Sidebar`; está en `Workspace.tsx:377`.
   - Decision 8 ubica el panel central en `Workspace.tsx:383`; está en `Workspace.tsx:382-386`.
   - El GIVEN del scenario "Collapsing resets the cursor" todavía dice "cursor index is 4", que es el valor del atom que Decision 2 declara no observable. Conviene reescribirlo como "a row holds `data-nav-selected`".
   - `openspec validate` avisa que dos requirements superan los 500 caracteres. No bloquea.

### Sin hallazgos en

- **Seguridad:** no hay escrituras nuevas al PTY, y `data-cursor-label` llega al CSS por `attr()`, sin HTML.
- **Ctrl+Enter:** `ctrlEnterOwner` (`sessionOpenIntent.ts:26-35`) junto con `SIDEBAR_SELECTED_SESSION_SELECTOR` (`sessionOpenIntent.ts:5`) y `useKeyboardShortcuts.ts:364` le ceden el evento al handler de la zona, que despacha el ctrl-click sobre el icon con `data-session-id`.
- **Hotkeys d/r:** pasar el mouse sobre un icon ahora coincide con `[data-nav-item]:hover` (`Sidebar.tsx:99`). Igual no pasa nada, porque Rename y Delete viven en el portal del tooltip, y el handler retorna sin `preventDefault`, así que la tecla sigue hacia el terminal.
- **Ring visible:** el indicador `md` mide 10px dentro de un icon de 16px (`SessionIndicator.tsx:33`), así que el inset ring no queda tapado.
- **Signal del jump:** `consumeJumpSignal` (`shortcutSignals.ts:17-22`) sigue funcionando con una sola instancia del controller.
- **Rollback:** el cambio es solo de frontend.

VERDICT: REVISE
