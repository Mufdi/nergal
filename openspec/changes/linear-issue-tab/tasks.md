## 1. Store: open-as-tab action

- [x] 1.1 Test (Red): en `src/stores/linearIssueTab.test.ts` (con `vi.mock("@/lib/tauri")` como `linearPrefsAtoms.test.ts:4-5`), cubrir los scenarios "Open as tab", "Reopening an issue reactivates its tab", "Several issues coexist as tabs", "Tab label" y "No active session" sobre `openLinearIssueTabAction` con `createStore`
- [x] 1.2 Agregar `openAsTab: "Open as tab (T)"` a `LINEAR_ACTION_LABELS` en `src/stores/linear.ts`
- [x] 1.3 Agregar `openLinearIssueTabAction` en `src/stores/linear.ts` (id `linear-issue:<id>`, `data: { issueId }`, label `identifier + title` o `"Issue"`, toast sin sesión), importando `openTabAction` de `./rightPanel`
- [x] 1.4 Confirmar que 1.1 pasa a Green con `pnpm test`

## 2. Tab component and render

- [x] 2.1 Screenshot check: tab `linear-issue` de una columna vs el spec "Tab shows the issue as a document with the detail's actions" (comparar con un tab `clickup-task` abierto)
- [x] 2.2 Agregar `data-linear-nav-root` al contenedor externo de `LinearIssueBody` solo en la rama placeholder y en la rama del tab (no en la del modal) en `src/components/linear/LinearTaskView.tsx`
- [x] 2.3 Crear `src/components/linear/LinearIssueTab.tsx` (toolbar y verbos sobre `c.issueId`, no el prop raíz; estado local de issueId, controller, foco al nav root, listeners de verbos `S/W/P/B/R/C` y `Ctrl+←/→` acotados al wrapper, header con history nav + título + `LinearVerbToolbar`, body `layout="tab"`)
- [x] 2.4 Reemplazar el placeholder de `case "linear-issue"` en `src/components/layout/RightPanel.tsx` por `LinearIssueTab` (placeholder "Select an issue" sin `issueId`)

## 3. Floating detail: button and T verb

- [x] 3.1 Test (Red): en `src/stores/linearTabVerb.test.ts`, cubrir `resolveLinearTabVerb` contra los scenarios "T on a panel row opens a tab", "T on a panel row wins over an open floating detail" (elige la fila, `fromModal` false), "T inside the floating detail converts it to a tab" (elige el modal, `fromModal` true), "T is ignored while typing" (`inField`) y "T with a modifier is ignored" (ctrl, alt, shift, meta); más fuera de la zona `linear` y otra tecla devuelven `null`
- [x] 3.2 Crear `src/stores/linearTabVerb.ts` con `resolveLinearTabVerb`
- [x] 3.3 Agregar `onConvertToTab` a `LinearVerbToolbar` con el botón `PanelRight` "Open as tab (T)" en `src/components/linear/LinearTaskView.tsx`
- [x] 3.4 En `src/components/linear/LinearTaskDetail.tsx`: `convertToTab(id, fromModal)` (sin sesión: toast y salir antes de `suppressLinearDetailCloseFocus()`; con `fromModal`, `setFocusZone("panel")` antes de `setIssueId(null)`), `"KeyT"` en `VERB_KEYS` vía `resolveLinearTabVerb`, deps del efecto `openIssueTab` y `setIssueId` sin `eslint-disable`, y pasar `onConvertToTab` a la toolbar
- [x] 3.5 Confirmar que 3.1 pasa a Green con `pnpm test`

## 4. Docs

- [x] 4.1 Actualizar `docs/patterns.md` §13 y §1.5 para incluir Linear (`linear-issue`, `T`)

## 5. Review findings

- [x] 5.1 Test (Red): en `src/stores/linearIssueTabLabel.test.ts`, el label de `openLinearIssueTabAction` con snapshot cuando el issue no está en el mirror, y el mirror gana sobre el snapshot
- [x] 5.2 `openLinearIssueTabAction` acepta snapshot opcional; `convertToTab` lo pasa desde `c.issue`
- [x] 5.3 `Ctrl+←/→` del modal ignora eventos dentro de la zona `panel`
- [x] 5.4 `autoFocus` en `useLinearIssueController`, `LinearIssueTab` pasa `false`; `stepHistory` estable con `useCallback`
- [x] 5.5 Foco del tab ya activo: `tabOpenedSignalAtom` en el efecto del tab y guard en `RightPanel`
- [x] 5.6 `RowAction` "Open as tab (T)" por fila en `LinearPanel.tsx`
- [x] 5.7 Verbos del tab con ref de estado vivo (listener instalado una vez); `docs/patterns.md` §1.5 y §13 reajustadas

## 6. Verification

- [x] 6.1 `npx tsc --noEmit` sin errores
- [x] 6.2 `pnpm test` en verde (incluye `src/stores/linearIssueTab.test.ts`)
- [x] 6.3 Sin cambios en Rust: no se corre `cargo`
- [x] 6.4 Auditoría de comentarios añadidos: `git diff -U0 main | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'` y revisar que cada uno sea WHY
- [x] 6.5 Walk manual en la app (`pnpm tauri dev`), con sesión activa y Linear configurado:
  - [x] 6.5.1 Abrir un issue en el detalle flotante: la toolbar muestra "Open as tab (T)"; al hacer clic se crea el tab, el modal se cierra y el foco queda en el tab (sin pulsar nada más, `↑/↓` mueve el cursor del tab)
  - [x] 6.5.2 Panel Linear: seleccionar una fila y pulsar `T` abre el tab sin abrir el detalle; con el detalle abierto sobre otro issue, `T` sobre una fila abre el issue de la fila y deja el modal abierto
  - [x] 6.5.3 Detalle flotante abierto: `T` convierte a tab; con el cursor en el textarea de comentario, `T` escribe la letra y no abre nada
  - [x] 6.5.4 Repetir `T` sobre el mismo issue: reactiva el tab existente, sin duplicar
  - [x] 6.5.5 Abrir dos issues como tab: `S/W/P/B/R/C` actúan solo en el tab con foco; drill-in a un sub-issue y `Ctrl+←/→` recorren el historial solo de ese tab
  - [x] 6.5.6 Cambiar de sesión y volver: los tabs siguen abiertos; sin sesión activa, `T` muestra el toast, el modal no se cierra y al cerrarlo con Esc el foco vuelve al panel
  - [x] 6.5.7 Con un tab abierto, forzar un sync (`linear:changed`): el tab no parpadea ni se cierra
  - [x] 6.5.8 Con el detalle abierto sobre B y un tab abierto sobre A con drill-in: `Ctrl+←` con el foco en el tab retrocede solo el tab; con el foco en el modal retrocede solo el modal
  - [x] 6.5.9 Con un tab `linear-issue` activo en la sesión A, cambiar a B y volver a A: el foco queda en el terminal y lo escrito llega al prompt
  - [x] 6.5.10 Con el tab de A activo, abrir A en el detalle flotante (chip del TopBar) y pulsar `T`: el modal se cierra y `↑/↓` y `S/W/P/B/R/C` responden en el tab sin hacer clic
  - [x] 6.5.11 Pasar el cursor por una fila del panel Linear: aparece "Open as tab (T)" (icono `PanelRight`); al hacer clic se abre el tab sin abrir el detalle
  - [x] 6.5.12 Convertir a tab un sub-issue abierto por drill-in: el tab muestra su identificador y título, no "Issue"
