## Revisión del plan FRI-605 (`linear-issue-tab`)

Contrasté el plan con el código del worktree. Casi todo lo que el plan da por hecho es correcto:

- `openTabAction` deduplica por `id` en `rightPanel.ts:171`.
- `FloatingPanel` no usa portal, así que `closest()` funciona.
- El panel de Linear tiene `tabIndex={-1}` y `data-focus-zone="linear"` (`LinearPanel.tsx:843`).
- Los tabs viven solo en memoria, porque `sessionScopedMapAtom` no persiste nada.
- `KeyT` a secas no está tomado en ningún lugar; `Shift+T` y `Ctrl+T` son globales y el guard de modifiers los descarta.
- `rightPanel.ts` no importa `linear.ts`, así que no hay import cycle.
- El MODIFIED del spec copia completo el requirement original.

### Issues

1. **Medium**: con el detalle flotante abierto, `T` en una fila del panel abre el issue equivocado.
   - El listener resuelve `issueId ?? selectedRow` (`LinearTaskDetail.tsx:69`), así que gana el issue del modal y no la fila seleccionada.
   - Esto contradice el scenario "T on a panel row opens a tab", que exige el issue A de la fila.
   - Fix: para `KeyT`, si `inPanelZone`, usar primero `selectedRow.dataset.issueId`.
   - ClickUp arrastra el mismo defecto. Al copiarlo, el plan lo hereda.

2. **Medium**: el test 3.1 sobre `shouldCloseDetailOnConvert(inPanelZone)` no prueba nada útil.
   - Equivale a `!inPanelZone` y no puede cubrir "T with a modifier is ignored".
   - Fix: extraer un resolver puro, por ejemplo `resolveLinearTabVerb({ code, mods, inField, inLinearZone, inPanelZone, detailIssueId, selectedRowId })`.
   - Debe devolver `{ id, fromModal } | null`.
   - Así quedan cubiertos los modifiers, `inField`, el issue elegido en panel o modal (issue 1) y el cierre del modal.

3. **Medium**: el paso 5 es ambiguo sobre el orden entre la sesión y `suppressLinearDetailCloseFocus()`.
   - Si se activa el flag sin sesión y el modal no se cierra, el flag de módulo queda activo.
   - Entonces el siguiente cierre con Esc no devuelve el foco al panel (`LinearTaskDetail.tsx:111`).
   - Fix: escribir explícitamente `if (!activeSessionId) { openTab(id); return; }` antes de activar el flag y cerrar el modal.

4. **Low**: el plan no dice con qué id trabajan el toolbar y los verbos del tab.
   - `ClickUpTaskTab` usa `c.taskId` y el estado local, que siguen al drill-in.
   - Usar la prop `issueId` (la raíz) haría que los verbos actúen sobre el issue padre después de un drill-in.
   - Fix: indicar `c.issueId` o el estado local en el paso 3.

5. **Low**: al test 1.1 le falta `vi.mock("@/lib/tauri")`.
   - `linear.ts` importa `invoke` y `listen` al cargar el módulo.
   - Hay que replicar el patrón de `src/stores/linearPrefsAtoms.test.ts:4-5`.

6. **Low**: el paso 5 pide "agregar `convertToTab` o sus dependencias" a las deps del effect, sin decidir cuál.
   - `convertToTab` se recrea en cada render y el listener se volvería a registrar siempre.
   - Fix: agregar `openIssueTab` y `setIssueId` a las deps. Es estable y no requiere el `eslint-disable` de ClickUp.

### Sin observaciones

- **Doble zona**: la mitigación es correcta. El tab no lleva `data-focus-zone="linear"`, así que el listener del modal lo ignora.
- **Issue que sale del mirror**: D3 se sostiene con `includeStale` y `mirrorIssue ?? detail?.issue`. El caso sin payload renderiza un contenedor vacío, sin crash.
- **Security**: no hay superficie nueva. Es frontend puro, sin IPC nuevo ni URLs.
- **Rollback**: basta con un revert del commit. No toca Rust, DB ni el registry de shortcuts.

VERDICT: REVISE
