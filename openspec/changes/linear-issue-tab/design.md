## Context

ClickUp ya resuelve este problema (`docs/patterns.md` §13): un controller compartido más un body parametrizado por `layout`, renderizados en el modal y en un tab. Linear ya tiene la mitad: `useLinearIssueController` y `LinearIssueBody` con `layout: "modal" | "tab"` existen. Faltan la action que abre el tab, el componente del tab, el verbo `T` y el botón.

```mermaid
flowchart TD
  A[Fila del panel + T] --> O[openLinearIssueTabAction]
  B[Detalle flotante + T o boton] --> C[convertToTab]
  C --> O
  C --> D[Cerrar modal + suprimir foco de cierre]
  O -->|sin sesion activa| X[Toast informativo]
  O -->|tab existe| R[Reactivar tab]
  O -->|tab nuevo| N[Crear linear-issue:id]
  R --> T[LinearIssueTab]
  N --> T
```

## Decisions

### D1. El tab usa su propia instancia del controller con estado local

`LinearIssueTab` llama `useLinearIssueController({ issueId, setIssueId })` con `useState` local, igual que `ClickUpTaskTab`. El historial de drill-in queda independiente del modal. El cache SWR (`detailCache`) es de módulo y se comparte sin trabajo extra.

Alternativas:
- Compartir `linearDetailIssueIdAtom` entre modal y tab. Descartada: abrir un sub-issue en el tab cambiaría el modal, y con dos tabs abiertos se pisarían.
- Un controller por sesión en un atom. Descartada: añade estado global sin necesidad, el cache de módulo ya evita el flash de carga.

### D2. Segundo `T` sobre un issue ya abierto reactiva el tab

El id del tab es `linear-issue:<issueId>` y `openTabAction` ya deduplica por id (`src/stores/rightPanel.ts:171`, rama `existingById`). No hace falta lógica nueva.

Alternativa: permitir varios tabs del mismo issue. Descartada: ClickUp no lo hace y duplicaría el foco y el cursor.

### D3. Si el issue sale del mirror, el tab sigue abierto

El controller ya usa `mirrorIssue ?? detail?.issue`, y la carga pide `linear_read_issues` con `includeStale: true`. El tab hereda ese fallback y no se cierra solo. Si no hay ni mirror ni payload, el body ya renderiza un contenedor vacío enfocable, sin crash.

Alternativas:
- Cerrar el tab al desaparecer el issue. Descartada: cierra contenido que el usuario está leyendo por un sync ajeno.
- Mensaje dedicado "issue no disponible". Descartada por alcance: el caso es raro y el estado actual no rompe nada. Queda fuera de este change.

### D4. Los verbos viven en dos listeners con alcance distinto

`T` va en el listener de `LinearTaskDetail` (siempre montado, cubre panel y modal), porque ahí ya viven `S/W/P/B/R/C`. El tab tiene su propio listener acotado a su wrapper (`wrapperRef.current.contains(target)`) con `S/W/P/B/R/C` y sin `T`: ya estás en un tab. Para saber si `T` vino del modal se usa `inLinearZone && !inPanelZone`, porque el panel y el modal llevan ambos `data-focus-zone="linear"` (gotcha de doble zona, §13).

Alternativa: un único listener global para ambos. Descartada: con varios tabs abiertos dispararía el verbo en todos.

### D5. `T` no necesita entrada en el registry

Los verbos de letra suelta no son entradas de `src/stores/shortcuts.ts` (`docs/patterns.md` §1.5); verificado que `KeyT` no aparece ahí. No colisiona con la never-bind list de `docs/shortcuts.md`, que solo cubre señales de terminal, IME y readline.

## Risks

- El listener del tab y el del modal podrían disparar juntos. Mitigación: el tab no lleva `data-focus-zone="linear"`, así que el listener del modal ignora los eventos que nacen dentro de él.
- Foco tras convertir desde el modal. Mitigación: reusar `suppressLinearDetailCloseFocus` (`src/stores/linear.ts:333`) antes de cerrar.

## Revision 1: iprev round 1

- **Qué issue abre `T`.** Con el modal abierto, resolver `issueId ?? selectedRow` hace que `T` sobre una fila abra el issue del modal. Decisión: un resolver puro `resolveLinearTabVerb` que, dentro de la zona `panel`, prefiere la fila seleccionada. Alternativa descartada: copiar el cálculo de ClickUp (mismo defecto); ClickUp queda sin tocar por alcance.
- **Testabilidad.** Una función `!inPanelZone` no cubre modificadores ni campos. El resolver recibe `code`, modificadores, `inField`, zonas e ids, y devuelve `{ id, fromModal } | null`, así los scenarios de teclado se prueban en vitest sin DOM.
- **Orden sin sesión.** El chequeo de sesión va antes de `suppressLinearDetailCloseFocus()`. Sin sesión: toast, el modal queda abierto y el flag intacto. ClickUp cierra el modal igualmente; Linear no lo copia.
- **Id del tab.** Toolbar y verbos del tab usan `c.issueId` (sigue el drill-in), no el prop raíz.
- **Deps del efecto.** `openIssueTab` y `setIssueId`, sin `convertToTab` ni `eslint-disable`.

## Revision 2: iprev round 2

- **Foco tras convertir desde el modal.** `LinearIssueTab` enfoca su nav root solo con `focusZoneAtom === "panel"`, y ni `FloatingPanel` ni `openTabAction` actualizan esa zona. Decisión: `convertToTab` llama `setFocusZone("panel")` antes de `setIssueId(null)` cuando `fromModal`. No es lógica pura, así que se cubre en el walk manual. ClickUp queda fuera de alcance.
- **Ramas de `LinearIssueBody`.** Son tres (placeholder, modal, tab). El atributo `data-linear-nav-root` va solo en placeholder y tab.

## Revision 3: review findings

- **Row action.** The "Open as tab (T)" button per panel row (`ClickUpPanel` parity) enters the scope: a mouse-only user had no way to open the tab from the list. The row calls `openLinearIssueTabAction` directly. Delta spec gains "Row action opens a tab".
- **History keys.** The modal's `Ctrl+←/→` listener ignores events whose target is inside `[data-focus-zone='panel']`, so a focused tab steps only its own history. Alternative rejected: requiring the target inside the modal wrapper, which would also drop keys when focus rests on the body.
- **Focus.** `useLinearIssueController` takes `autoFocus` (default true, the modal's behavior); the tab passes `false` because its own effect already gates focus by `focusZoneAtom`, and the controller's unconditional timer stole focus from the terminal on a session switch. The picker-close refocus still runs after a real picker close. ClickUp is untouched.
- **Already-active tab.** Opening a tab that is already active does not remount it. The tab's focus effect also depends on `tabOpenedSignalAtom`, and `RightPanel` focuses its card only when focus is not already inside the panel; the tab registers its rAF first, so its nav root keeps focus.
- **Label.** `openLinearIssueTabAction` takes an optional `{ identifier, title }` snapshot; the modal passes the controller issue when the target is the open issue (the mirror excludes stale issues). The mirror lookup stays first.
- **Stable history step.** `stepHistory` is a `useCallback` over refs, and the tab keeps its verb state in a ref so the listener installs once per tab.
- **Close-out key.** `C` in the tab requires only an active session, same as `LinearTaskDetail` and the toolbar's `handleCloseOut` (which toasts without a session). ClickUp's bound-task check is not copied; no change.
