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
- `src/components/linear/LinearTaskView.tsx:1066-1092`: el contenedor externo enfocable (`tabIndex={0}`, `ref={setOuterRef}`) no tiene atributo de nav root. `LinearIssueBody` tiene tres ramas con contenedor propio: placeholder (`:1086`), contenido del modal y contenido del tab (`:1495-1498`, `if (isTab)`).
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
   - Test: `src/stores/linearIssueTab.test.ts` (vitest, `createStore`, siembra de `activeSessionIdAtom`, `linearIssuesAtom` y `tabStateMapAtom`). `linear.ts` importa `invoke`/`listen` al cargar: el test abre con `const invoke = vi.hoisted(...)` y `vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn() }))`, como `src/stores/linearPrefsAtoms.test.ts:4-5`.

2. Toolbar (`LinearTaskView.tsx`)
   - `LinearVerbToolbar` recibe `onConvertToTab?: () => void`. Si existe, renderiza primero `<ToolbarAction label={LINEAR_ACTION_LABELS.openAsTab}>` con icono `PanelRight` (agregar a los imports de lucide).
   - Agregar `data-linear-nav-root` solo en la rama placeholder (`:1086`, que también sirve al tab mientras carga) y en la rama del tab (`:1498`). NO en la rama del modal: el atributo es exclusivo del tab.

3. Resolver puro (`src/stores/linearTabVerb.ts`, nuevo)
   - `resolveLinearTabVerb({ code, mods: { ctrl, alt, meta, shift }, inField, inLinearZone, inPanelZone, detailIssueId, selectedRowId }): { id: string; fromModal: boolean } | null`.
   - Devuelve `null` si `code !== "KeyT"`, hay algún modificador, `inField`, o no está en la zona `linear`. Si no, elige el id: con `inPanelZone`, `selectedRowId ?? detailIssueId`; fuera del panel, `detailIssueId ?? selectedRowId`. `fromModal = !inPanelZone`.
   - Motivo: el listener actual resuelve `issueId ?? selectedRow` (`LinearTaskDetail.tsx` en el cálculo de `id`), así que con el modal abierto `T` sobre una fila abriría el issue del modal. ClickUp tiene el mismo defecto; no se copia ni se toca.

3b. Tab (`src/components/linear/LinearIssueTab.tsx`, nuevo)
   - El toolbar y los verbos usan el id vigente del controller (`c.issueId`, que sigue el drill-in), no el prop raíz `issueId`; `ClickUpTaskTab` hace lo mismo con `c.taskId`.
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
   - `convertToTab(id, fromModal)` en este orden exacto: `if (!activeSessionId) { openIssueTab(id); return; }` (la action muestra el toast y el modal queda abierto, sin tocar el flag); luego `openIssueTab(id)`; y solo si `fromModal`, `suppressLinearDetailCloseFocus()` y `setIssueId(null)`. Poner el flag sin cerrar el modal lo dejaría encendido y el siguiente cierre con Esc no devolvería el foco al panel (el efecto lo consume en `LinearTaskDetail.tsx:111`). ClickUp cierra el modal aunque no haya sesión (`ClickUpTaskDetail.tsx:66-71`); Linear no lo copia.
   - Si `fromModal`, llamar `setFocusZone("panel")` (`focusZoneAtom` de `@/stores/shortcuts`, ya importado en este componente) antes de `setIssueId(null)`: ni `FloatingPanel` ni `openTabAction` lo actualizan, y `LinearIssueTab` solo enfoca su nav root cuando `focusZoneAtom === "panel"`. Orden final con sesión: `openIssueTab(id)`, `suppressLinearDetailCloseFocus()`, `setFocusZone("panel")`, `setIssueId(null)`.
   - Agregar `"KeyT"` a `VERB_KEYS` y, para esa tecla, delegar en `resolveLinearTabVerb` (con `inPanelZone = !!target?.closest("[data-focus-zone='panel']")`); si devuelve `null` no se hace nada, si no, `convertToTab(id, fromModal)`.
   - Pasar `onConvertToTab={() => convertToTab(issueId, true)}` a `LinearVerbToolbar`.
   - Deps del efecto: agregar `openIssueTab` y `setIssueId` (estables), no `convertToTab` (se recrea en cada render). Sin `eslint-disable`: si `convertToTab` se declara dentro del efecto o usa solo esas deps, el lint queda limpio.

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
| 5 | `T` desde el panel cierra un modal ajeno o abre su issue | `fromModal = !inPanelZone` y el resolver prefiere la fila en el panel |
| 5 | El tab recién abierto no recibe foco | `setFocusZone("panel")` antes de cerrar el modal |
| 5 | Flag de foco queda encendido sin sesión | Chequeo de sesión antes de `suppressLinearDetailCloseFocus()` |
| 3 | Verbos duplicados modal + tab | El tab no lleva zona `linear` |

## Fuera de alcance

- Mensaje dedicado cuando el issue desaparece del mirror.
- Cambios en Rust, DB o `shortcuts.ts`.

## Revision 3: review findings

- `LinearPanel.tsx` (`LinearRow`): `RowAction` `LINEAR_ACTION_LABELS.openAsTab` con `PanelRight size={10}` antes de `send`, llama `openLinearIssueTabAction(issue.id)` (el botón por fila sale de "Fuera de alcance").
- `LinearTaskDetail.tsx`: el listener `Ctrl+←/→` sale si el target está dentro de `[data-focus-zone='panel']`; `convertToTab` pasa `c.issue` como snapshot de label cuando el id coincide.
- `src/stores/linear.ts`: `openLinearIssueTabAction(issueId, snapshot?)`; el mirror gana, el snapshot es el fallback antes de "Issue".
- `LinearTaskView.tsx`: opción `autoFocus` (default true) en `useLinearIssueController`, que gobierna el timer de 60 ms y el refoco al montar; `stepHistory` en `useCallback` con `setIssueIdRef`.
- `LinearIssueTab.tsx`: `autoFocus: false`; el efecto de foco depende también de `tabOpenedSignalAtom`; los verbos leen el estado vivo de un ref y el listener se instala una vez.
- `RightPanel.tsx`: la señal de tab abierto enfoca el card solo si el foco no está ya dentro del panel.
- `docs/patterns.md`: línea de §1.5 a <100 columnas y frase de §13 partida en dos.
