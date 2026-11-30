## Revisión del plan FRI-605, ronda 2

Contrasté las respuestas a la ronda 1 con el código del worktree. Los seis issues quedan resueltos:

- **Issue 1 (fila vs modal)**: resuelto. Dentro de la zona `panel`, `resolveLinearTabVerb` usa primero `selectedRowId`. El selector de fila no puede devolver filas del modal: `LinearTaskView.tsx` nunca emite `data-issue-id`.
- **Issue 2 (testabilidad)**: resuelto. El resolver puro cubre modifiers, `inField`, zona y elección de id en `src/stores/linearTabVerb.test.ts`.
- **Issue 3 (orden sin sesión)**: resuelto. El chequeo de sesión va antes de `suppressLinearDetailCloseFocus()`, así que el flag no queda encendido.
- **Issue 4 (id del tab)**: resuelto. Toolbar y verbos usan `c.issueId`, igual que `ClickUpTaskTab` con `c.taskId`.
- **Issue 5 (mock)**: resuelto. El patrón coincide con `src/stores/linearPrefsAtoms.test.ts:4-5`.
- **Issue 6 (deps)**: resuelto en lo que importa. El repo no tiene ESLint configurado, así que la frase sobre "lint limpio" no aplica. Las deps propuestas no dejan closures stale, porque `activeSessionId` ya está en el array.

### Issues nuevos

1. **Low**: al convertir desde el modal, el tab puede no recibir el foco.
   - `LinearIssueTab` enfoca el nav root solo si `focusZoneAtom === "panel"` (patrón de `ClickUpTaskTab.tsx:67-75`).
   - `FloatingPanel` no actualiza `focusZoneAtom`, y `openTabAction` tampoco (`rightPanel.ts:160-190`).
   - Escenario: el detalle se abre con la zona en `terminal` o `sidebar` y luego se pulsa `T`. El modal se cierra con el foco suprimido y el tab queda sin foco.
   - Esto contradice el walk 5.5.1 ("el foco queda en el tab") y el scenario del toolbar.
   - Fix: en `convertToTab`, cuando `fromModal` es true, llamar `setFocusZone("panel")` antes de `setIssueId(null)`. ClickUp hereda el mismo defecto y queda fuera de alcance.

2. **Low**: los facts de implementación hablan de "dos ramas" en `LinearIssueBody`, pero hay tres.
   - Son el placeholder (`:1084`), el contenido del modal y el contenido del tab (`:1495`).
   - El paso 2 apunta a las ramas correctas (placeholder y tab). Solo hay que corregir la descripción para que nadie agregue el atributo a la rama del modal.

### Sin observaciones

- **Doble zona**: el tab vive dentro de `data-focus-zone="panel"` (`RightPanel.tsx:191,253`) y no lleva zona `linear`. Por eso el resolver devuelve `null` dentro del tab.
- **Label**: Linear tiene un solo atom de issues (`linear.ts:220`) y `identifier` es opcional (`:115`). El fallback a solo `title` o a `"Issue"` es correcto.
- **`T` dos veces**: la rama `existingById` reactiva el tab y no lo duplica.
- **Security y rollback**: sin cambios respecto a la ronda 1. Es frontend puro y se revierte con un revert del commit.

VERDICT: APPROVED
