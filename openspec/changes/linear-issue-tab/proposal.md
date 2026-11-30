Linear: FRI-605

## Why

En ClickUp una tarea se abre como tab del panel derecho con el botón "Open as tab" o la tecla `T`. Linear no tiene esa acción: ni el panel ni el detalle flotante la ofrecen. El tipo de tab `linear-issue` existe desde el primer change de Linear, pero solo renderiza un placeholder y nada lo abre.

Ceremonia: standard (un módulo, tier M, riesgo bajo). Es frontend puro.

## What Changes

- Botón "Open as tab (T)" en la toolbar del detalle flotante de issue.
- Tecla `T` sobre la fila seleccionada del panel Linear y dentro del detalle flotante.
- Nueva action `openLinearIssueTabAction`: abre un tab no singleton `linear-issue:<issueId>` o reactiva el existente.
- Nuevo componente `LinearIssueTab`: el issue como documento de una columna, con el mismo controller, cache SWR y acciones que el detalle.
- `RightPanel` renderiza `LinearIssueTab` en lugar del placeholder.
- Desde el detalle flotante, convertir a tab cierra el modal sin devolver el foco al panel.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `linear-task-panel`: agrega el requirement "Linear issue as a document tab" y amplía la navegación por teclado con la tecla `T`.

## Impact

- `src/stores/linear.ts`: action nueva y label nuevo.
- `src/components/linear/LinearIssueTab.tsx`: archivo nuevo.
- `src/components/linear/LinearTaskView.tsx`: `LinearVerbToolbar` recibe `onConvertToTab`.
- `src/components/linear/LinearTaskDetail.tsx`: verbo `T` y botón.
- `src/components/layout/RightPanel.tsx`: render del tab.
- Sin cambios en Rust, en la base de datos ni en `src/stores/shortcuts.ts` (los verbos de letra suelta no son entradas del registry).
- Specs y docs: `docs/patterns.md` §13 deja de describir solo ClickUp.
