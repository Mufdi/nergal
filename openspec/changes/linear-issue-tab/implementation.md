## Verified codebase facts (do not re-assume)

Line numbers verificados contra el árbol de este worktree (base `main`).

Tab type y store:
- `src/stores/rightPanel.ts:10`: `TabType` ya incluye `"linear-issue"`.
- `src/stores/rightPanel.ts:29`: label del tipo `"Issue"`; `:49` categoría `"document"`.
- `src/stores/rightPanel.ts:69`: `SINGLETON_TYPES` NO incluye `linear-issue`; el tab es no singleton sin cambios.
- `openTabAction` (`src/stores/rightPanel.ts:171`, rama `existingById`) deduplica por `tab.id` y no hace nada sin sesión activa.
- `src/stores/linear.ts:220`: `linearIssuesAtom`; `:246`: `linearDetailIssueIdAtom`; `:84`: `linearClosureOfferAtom`.
- `src/stores/linear.ts:333-340`: `suppressLinearDetailCloseFocus` y `consumeLinearDetailCloseFocusSuppress` (flag de módulo, ya usado por spawn-worktree).
- `src/stores/linear.ts:407`: `LINEAR_ACTION_LABELS` (aquí va el label nuevo `openAsTab`).
- `src/stores/linear.ts:6-17`: ya importa `toastsAtom`, `activeSessionIdAtom`; falta importar `openTabAction` de `./rightPanel`.
- `src/stores/clickup.ts:410`: `openClickUpTaskTabAction` es la plantilla exacta de la action nueva (Linear no tiene equivalente).
- El `suppressCloseFocusRef` de ClickUp es local al componente; Linear usa el flag de módulo de `src/stores/linear.ts:333`.

Linear UI:
- `src/components/layout/RightPanel.tsx:493-494`: `case "linear-issue"` devuelve `<PlaceholderView label="Linear issue" />`. El caso ClickUp equivalente está en `:485-490`.
- `src/components/linear/LinearTaskView.tsx:233`: `useLinearIssueController({ issueId, setIssueId })`.
- `src/components/linear/LinearTaskView.tsx:231`: tipo `LinearIssueController`.
- `src/components/linear/LinearTaskView.tsx:1056-1064`: `LinearIssueBody({ c, layout: "modal" | "tab" })`; el layout `tab` ya existe (`isTab`).
- `src/components/linear/LinearTaskView.tsx:1066-1092`: el contenedor externo enfocable (`tabIndex={0}`, `ref={setOuterRef}`) no tiene atributo de nav root; hay dos ramas (placeholder y contenido).
- `src/components/linear/LinearTaskView.tsx:1543` y `:1571`: `LinearIssueHistoryNav` y `LinearIssueTitleContent`, ya exportados.
- `src/components/linear/LinearTaskView.tsx:1595`: `ToolbarAction` exportado.
- `src/components/linear/LinearTaskView.tsx:1632`: `LinearVerbToolbar({ issueId })`; no recibe callback de convertir.
- `src/components/linear/LinearTaskView.tsx:347,352,373`: la carga pide `linear_read_issues` con `includeStale: true` y el issue efectivo es `mirrorIssue ?? detail?.issue`.
- `src/components/linear/LinearTaskView.tsx:229`: `detailCache` es `Map` de módulo.
- `src/components/linear/LinearTaskDetail.tsx:52-100`: listener de verbos (`VERB_KEYS` en `:56`) con `VERB_KEYS = ["KeyS","KeyW","KeyP","KeyB","KeyR","KeyC"]`; exige `closest("[data-focus-zone='linear']")`; el issue es `issueId ?? selectedRow.dataset.issueId`.
- `src/components/linear/LinearTaskDetail.tsx:103-125`: efecto (consume el flag en `:111`) de foco al cerrar; consume el flag de suppress.
- `src/components/linear/LinearTaskDetail.tsx:179,200`: el wrapper `data-focus-zone="linear"` con `className="contents"` y la toolbar `{issueId && <LinearVerbToolbar issueId={issueId} />}`.
- `src/components/linear/LinearPanel.tsx:833,843`: la raíz del panel lleva `data-focus-zone="linear"`; la fila lleva `data-issue-id` (`:1611`). El panel vive dentro de la zona `panel`, el modal no: de ahí el gotcha de doble zona.
- `src/components/layout/Workspace.tsx:448`: `<LinearTaskDetail />` siempre montado.
- No existe `src/components/linear/LinearIssueTab.tsx`.
- `src/stores/shortcuts.ts`: sin ninguna coincidencia de `KeyT`. Los verbos de letra suelta no son entradas del registry (`docs/patterns.md` §1.5).

Piezas ClickUp a replicar:
- `src/stores/clickup.ts` `openClickUpTaskTabAction`: toast sin sesión, label del tab por nombre, `data: { taskId }`, `activate: true`.
- `src/components/clickup/ClickUpTaskDetail.tsx:62-71`: `suppressCloseFocusRef` + `convertToTab(id, fromModal)`.
- `src/components/clickup/ClickUpTaskDetail.tsx:107`: `KeyT` con `convertToTab(id, inClickupZone && !inPanelZone)`.
- `src/components/clickup/ClickUpTaskView.tsx:1482-1553`: `TaskVerbToolbar` con `onConvertToTab` y el botón `PanelRight` "Open as tab (T)".
- `src/components/clickup/ClickUpTaskTab.tsx`: tab completo (estado local, foco al nav root, listeners acotados al wrapper).
- `src/components/clickup/ClickUpTaskView.tsx:1355`: `data-clickup-nav-root`.
- `src/components/clickup/ClickUpPanel.tsx:1311`: `RowAction` "Open as tab" en la fila (Linear NO lo pide en este change; ver Fuera de alcance).

Tests: vitest solo incluye `src/**/*.test.ts` (`vitest.config.ts`), no `.tsx`. Patrón de store con `createStore` en `src/stores/sessionActivation.test.ts`.

## Plan

Orden de ejecución, test-first en cada paso.

1. Store (`src/stores/linear.ts`)
   - Importar `openTabAction` de `./rightPanel`.
   - Agregar `openAsTab: "Open as tab (T)"` a `LINEAR_ACTION_LABELS`.
   - Agregar `openLinearIssueTabAction = atom(null, (get, set, issueId: string) => ...)`: sin sesión activa, toast `{ message: "Open as tab", description: "Tabs are session-scoped — select a session first.", type: "info" }` y salir. Si no, `set(openTabAction, { tab: { id: \`linear-issue:${issueId}\`, type: "linear-issue", label, data: { issueId } }, activate: true })`. `label` = `${identifier} ${title}` si el issue está en `linearIssuesAtom`, o `"Issue"` si no (identifier opcional: usar solo `title` si falta).
   - Test: `src/stores/linearIssueTab.test.ts` (vitest, `createStore`, siembra de `activeSessionIdAtom`, `linearIssuesAtom` y `tabStateMapAtom`).

2. Toolbar (`LinearTaskView.tsx`)
   - `LinearVerbToolbar` recibe `onConvertToTab?: () => void`. Si existe, renderiza primero `<ToolbarAction label={LINEAR_ACTION_LABELS.openAsTab}>` con icono `PanelRight` (agregar a los imports de lucide).
   - Agregar `data-linear-nav-root` al contenedor externo de `LinearIssueBody` en ambas ramas (`:1086` y `:1498`) para que el tab enfoque ahí.

3. Tab (`src/components/linear/LinearIssueTab.tsx`, nuevo)
   - Copia estructural de `ClickUpTaskTab.tsx`: `useState(rootIssueId)`, controller con `setIssueId` que ignora `null`, `wrapperRef`, efecto de foco al nav root cuando `focusZoneAtom === "panel"`.
   - Listener de verbos `S/W/P/B/R/C` acotado a `wrapperRef.current.contains(target)`, con las mismas reglas que `LinearTaskDetail`: `R` solo si el issue está bound o pinned; `C` solo con sesión activa (en Linear no exige bound; replicar `LinearTaskDetail.tsx`, no ClickUp).
   - Listener `Ctrl+←/→` para `c.stepHistory`, acotado al wrapper.
   - Header: `LinearIssueHistoryNav`, `LinearIssueTitleContent`, `LinearVerbToolbar` sin `onConvertToTab`, todo dentro de `TooltipProvider delay={0}`.
   - Body: `<LinearIssueBody c={c} layout="tab" />`.
   - No lleva `data-focus-zone="linear"` (así el listener del modal lo ignora).

4. Render (`RightPanel.tsx:493`)
   - Importar `LinearIssueTab`; el caso lee `tab.data?.issueId` y devuelve `<LinearIssueTab key={tab.id} issueId={issueId} />`, o `<PlaceholderView label="Select an issue" />` sin id. Copia del patrón de `:485-490`.

5. Detalle flotante (`LinearTaskDetail.tsx`)
   - `useSetAtom(openLinearIssueTabAction)`.
   - `convertToTab(id, fromModal)`: llama la action; si `fromModal`, `suppressLinearDetailCloseFocus()` y `setIssueId(null)`. Orden: la action primero, para que un toast de "sin sesión" no cierre el modal; si no hay sesión activa, no cerrar el modal (`if (!activeSessionId) return` tras la action, o leer el resultado vía `activeSessionId`).
   - Agregar `"KeyT"` a `VERB_KEYS`. Calcular `inPanelZone = !!target?.closest("[data-focus-zone='panel']")` y llamar `convertToTab(id, !inPanelZone)` (aquí `inLinearZone` ya está garantizado por el guard existente).
   - Pasar `onConvertToTab={() => convertToTab(issueId, true)}` a `LinearVerbToolbar`.
   - Agregar `convertToTab` o sus dependencias al array de deps del efecto.

6. Docs
   - `docs/patterns.md` §13: una frase indicando que Linear sigue el mismo contrato (`LinearIssueTab`, tipo `linear-issue`, id `linear-issue:<id>`). §1.5 agrega `T` de Linear a la lista de verbos de letra suelta de ClickUp.

## Edge cases

- `T` con la fila seleccionada pero el modal cerrado: `fromModal` es false; no se cierra nada.
- `T` dentro de un `INPUT`, `TEXTAREA` o `.cm-editor`: el guard `inField` existente lo ignora.
- Sin sesión activa desde el modal: toast y el modal permanece abierto, para no perder el contexto.
- Issue fuera del mirror con tab abierto: ver D3 de `design.md`; no se agrega código.
- Dos tabs abiertos: los listeners del tab filtran por wrapper; el del modal filtra por zona `linear`, que el tab no lleva.
- El tab es en memoria como todos los tabs: sobrevive el cambio de sesión, no el reinicio.

## Riesgos por fase

| Fase | Riesgo | Mitigación |
|---|---|---|
| 3 | Foco del tab no llega al nav root | Atributo `data-linear-nav-root` + efecto por `focusZoneAtom`, igual que ClickUp |
| 5 | El modal pelea foco al cerrar | `suppressLinearDetailCloseFocus()` antes de `setIssueId(null)` |
| 5 | `T` desde el panel cierra un modal ajeno | `fromModal = !inPanelZone` |
| 3 | Verbos duplicados modal + tab | El tab no lleva zona `linear` |

## Fuera de alcance

- Botón "Open as tab" por fila en el panel (ClickUp lo tiene en `ClickUpPanel.tsx:1311`; el issue pide solo botón en el detalle y la tecla `T`).
- Mensaje dedicado cuando el issue desaparece del mirror.
- Cambios en Rust, DB o `shortcuts.ts`.
