
## Frontend review

Alcance: `git diff main...HEAD -- src docs`. `npx tsc --noEmit` pasa. La estructura replica `ClickUpTaskTab`: header `border-b border-border/50 px-2 py-1`, `TooltipProvider delay={0}`, `ToolbarAction` de `size-5`, icono `PanelRight size={12}`, sin colores crudos.

1. **important** `src/components/linear/LinearIssueTab.tsx:106-115`. El efecto de `Ctrl+←/→` depende de `c.stepHistory`, que es una `function` recreada en cada render (`LinearTaskView.tsx:320`). El listener global se desuscribe y resuscribe en cada render del tab (sync, drill-in, tecleo en comentarios). Escenario: cada `linear:changed` o cambio de estado local reinstala un `keydown` en `window`. Fix: estabilizar `stepHistory` con `useCallback` en el controller (usa solo refs y `setIssueId`), o guardarlo en un `useRef` actualizado cada render y dejar el efecto con deps `[]`. No copiar el `eslint-disable` con `[]` de ClickUp: deja un closure viejo.

2. **important** `src/components/linear/LinearPanel.tsx:1461` (`RowAction`). ClickUp ofrece un `RowAction` "Open as tab (T)" con `PanelRight size={10}` en cada fila (`ClickUpPanel.tsx:1311`). Linear no lo agrega. Escenario: un usuario con mouse no puede abrir el tab desde la lista; debe abrir el modal y usar el botón. La letra `T` tampoco se anuncia en la fila. Fix: agregar `RowAction` con `LINEAR_ACTION_LABELS.openAsTab` que llame `openLinearIssueTabAction`, dentro del grupo `group-hover:flex group-data-[nav-selected=true]:flex`. Si el scope lo excluye, anotarlo en `design.md`.

3. **nit** `src/components/linear/LinearIssueTab.tsx:97-98`. `KeyC` abre el closure offer para cualquier issue con sesión activa. ClickUp exige `id === boundTaskId`. Escenario: `C` en un issue no vinculado abre "close out" sobre algo que la sesión no trabaja. Verificar que coincida con el handler del modal (`LinearTaskDetail.tsx`, mismo criterio) y que `handleCloseOut` del toolbar hace lo mismo. Si es intencional, sin cambio.

4. **nit** `src/components/linear/LinearIssueTab.tsx:55-93`. El efecto de verbos reinstala el listener cuando cambian `boundIssueId`, `pinnedIssueIds`, `activeSessionId` y seis setters. Es el mismo patrón que ClickUp, pero con dos instancias de tab abiertas hay N listeners globales. Sin bug (el `wrapperRef.contains` filtra). Mejora opcional: un ref con el último estado.

5. **nit** `src/components/linear/LinearTaskView.tsx:1089`. `data-linear-nav-root` solo en la rama placeholder del tab y en el tab body. Correcto frente a la spec. En ClickUp el placeholder no lleva el atributo; Linear sí, lo cual es mejor (el foco vuelve durante el loading). Sin cambio.

6. **nit** `src/components/linear/LinearTaskView.tsx:1086-1094`. La rama placeholder del tab tiene `tabIndex={0}` y `outline-none` sin anillo de foco. Igual que ClickUp y que el body (`outline-none`), así que el indicador de foco depende del cursor `data-nav-selected`. Se cumple la convención `:focus` + `ring-inset` solo en botones existentes; el diff no agrega estilos de foco nuevos ni `:focus-visible`. Sin cambio.

7. **nit** `src/components/layout/RightPanel.tsx:498`. `PlaceholderView label="Select an issue"` es coherente con "Select a task" / "Select a note" / "Select a change". Sin cambio.

8. **nit** `docs/patterns.md:96`. La línea de §1.5 supera las 100 columnas tras agregar `Linear (S/W/P/B/R/C/T)`. Reajustar el salto de línea. En §13 (`patterns.md:587-590`) la frase "decides from the `panel` zone which one a `T` belongs to" es correcta; la oración de §13 tiene 28 palabras, cortarla en dos.

9. **nit** `src/components/linear/LinearIssueTab.tsx:120`. `TooltipProvider` envuelve `HistoryNav` y el título. ClickUp lo deja fuera de esos dos. No daña; solo diferencia menor.

Accesibilidad: el botón nuevo hereda `aria-label` y `TooltipContent` de `ToolbarAction`. Los chevrons de historial tienen `aria-label` Back/Forward. Sin hallazgos.

Anti-slop: sin gradientes, sin glassmorphism, sin colores crudos nuevos, tokens `border-border/50`, `text-muted-foreground`. Sin hallazgos.

React: `key={tab.id}` en `RightPanel` fuerza remount correcto al cambiar de tab. Cleanup de `requestAnimationFrame` y listeners presente. `convertToTab` está en `useCallback` con deps correctas.

## Adversarial review

Alcance: `git diff main...HEAD -- src docs`. `npx tsc --noEmit` limpio. `pnpm test`: 66 archivos, 798 tests en verde.

1. **important** `src/components/linear/LinearTaskDetail.tsx:187-201` junto con `src/components/linear/LinearIssueTab.tsx:103-115`.
   - Defecto: el listener `Ctrl+←/→` del modal no tiene alcance. Corre en todo `window` mientras el modal está abierto.
   - El tab agrega un segundo listener. Con el modal abierto y foco en el tab, una sola tecla mueve los dos historiales.
   - Escenario: modal en B con drill-in B→B1 y tab A con drill-in A→A1. El usuario hace clic en el body del tab y pulsa `Ctrl+←`.
   - Resultado: el tab vuelve a A y el modal vuelve de B1 a B. Contradice el scenario "Tab history is independent of the floating detail" (walk 5.5.5).
   - Fix: en el listener del modal, salir si `target?.closest("[data-focus-zone='panel']")`. Otra opción: exigir que el target esté dentro del wrapper `data-focus-zone="linear"` del modal.

2. **important** `src/components/linear/LinearTaskView.tsx:270-282`. El problema se ve desde `RightPanel.tsx:497`.
   - Defecto: el controller enfoca `contentRef` al montar. Lo hace síncrono en `:281` y otra vez a los 60 ms en `:273`, sin mirar `focusZoneAtom`.
   - En el tab, el efecto de `LinearIssueTab.tsx:51-58` sí filtra por zona `panel`. El controller lo anula.
   - Escenario: la sesión A tiene activo un tab `linear-issue`. El usuario cambia a B y vuelve a A.
   - `Workspace.tsx:161-166` devuelve el foco al terminal con doble rAF (unos 33 ms). A los 60 ms el timer del controller lo roba al tab.
   - El usuario escribe y el texto no llega al prompt. Es la clase BUG-09 que `src/lib/panelFocus.ts` documenta.
   - `ClickUpTaskTab` arrastra el mismo defecto por el mismo controller. Este change lo vuelve alcanzable en Linear, porque antes ningún tab `linear-issue` se montaba.
   - Fix: agregar al controller una opción `autoFocus` (default `true`) y pasar `false` desde `LinearIssueTab`. El efecto propio del tab ya enfoca el nav root solo con zona `panel`. En el drill-in el nodo enfocado se reutiliza, así que no pierde foco.

3. **nit** `src/components/linear/LinearTaskDetail.tsx:56-69` junto con `src/components/layout/RightPanel.tsx:107-117`.
   - Defecto: el foco puede quedar en el card del panel cuando el tab destino ya era el tab activo.
   - `openTabAction` sube `tabOpenedSignalAtom` y `RightPanel` enfoca el card `[data-focus-zone='panel']` en un rAF.
   - Si el tab no se remonta, ni el controller ni `LinearIssueTab` vuelven a enfocar su nav root. El efecto del tab no corre si `focusZone` ya era `panel`.
   - Escenario: el tab de A está activo. El usuario abre A en el modal desde el chip del TopBar (`TopBar.tsx:391`) y pulsa `T`.
   - El modal se cierra y el foco queda en el card. `S/W/P/B/R/C` y `↑/↓` no responden hasta hacer clic en el tab.
   - Fix: en `RightPanel.tsx:113`, enfocar el card solo si `!panel.contains(document.activeElement)`. Con ese cambio, el rAF del tab y el timer del controller ganan.

4. **nit** `src/stores/linear.ts:436-439`.
   - Defecto: el label sale solo de `linearIssuesAtom`, y ese atom no trae issues stale (`refreshLinearMirror` llama `linear_read_issues` sin `includeStale`).
   - Escenario: el usuario convierte a tab varios sub-issues o relaciones de otro equipo desde el modal. Todos quedan como "Issue" y no se distinguen en la `TabBar`.
   - La spec fija "Issue" como fallback, así que no es una regresión.
   - Fix opcional: `convertToTab` pasa `c.issue` (que sí viene con `includeStale`) para armar el label cuando el mirror no lo tiene.

5. **nit** `src/components/linear/LinearIssueTab.tsx:103-115` (el hallazgo 1 del frontend review).
   - El efecto se resuscribe en cada render porque `c.stepHistory` es una `function` nueva en cada render (`LinearTaskView.tsx:320`).
   - El listener siempre queda fresco. No hay closure viejo ni doble disparo, porque el cleanup corre antes del nuevo `addEventListener`. El costo es despreciable.
   - Por eso lo bajo a nit. El fix con `useCallback` en el controller sigue siendo válido.

Verificado sin hallazgos:
- **Issue equivocado con `T`**: `resolveLinearTabVerb` prefiere la fila dentro de la zona `panel`. El modal no emite `data-issue-id`, así que la fila nunca sale del modal.
- **Doble disparo de verbos**: el tab no lleva zona `linear`, así que el listener del modal lo ignora. `RightPanel` monta solo el tab activo (`DocumentContent tab={activeTab}`). Nunca hay dos `LinearIssueTab`, ni un `LinearPanel` oculto, montados a la vez.
- **`T` al escribir**: el guard `inField` de `LinearTaskDetail.tsx:80-85` corre antes del branch `KeyT`. El UI de Linear no tiene `contenteditable` ni `<select>`.
- **Colisiones**: `KeyT` sin modificadores no aparece en `shortcuts.ts` ni en `useKeyboardShortcuts.ts`. `Ctrl+T`, `Shift+T` y `Ctrl+Shift+T` quedan fuera por el guard de modificadores.
- **Flag de suppress**: solo se arma con `fromModal` y sesión activa. En ese caso `issueId` no es null, así que `setIssueId(null)` dispara el efecto `:140` que lo consume.
- **Verbos tras drill-in**: el tab usa `c.issueId`, que sigue el estado local, no el prop raíz.
- **Issue fuera del mirror**: `includeStale` y `mirrorIssue ?? detail?.issue` lo cubren. Sin payload, el body renderiza un contenedor vacío.
- **Foco durante la carga**: la rama placeholder y la rama del tab devuelven un `div` en la misma posición. React reutiliza el nodo y el foco persiste.

Veredicto: aprobable tras corregir los hallazgos 1 y 2; los nits no bloquean.
