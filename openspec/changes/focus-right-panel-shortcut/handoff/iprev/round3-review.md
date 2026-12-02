## Review round 3: `focus-right-panel-shortcut` (FRI-648)

**Estado de los issues de round 2:**
- **#1 (medium, foco a un panel tapado).** Fullscreen quedó resuelto: el guard de `implementation.md` § Execution order, paso 3, chequea `terminalFullscreenAtom`, que es un `atom(false)` plano (`src/stores/layout.ts:67`) y ya se importa en `src/stores/shortcuts.ts:23`. Zen quedó resuelto **a medias** (ver issue 2).
- **#2 (low).** Resuelto. El test de `resolvedShortcutsAtom` pasó a task 1.3 (`shortcuts.test.ts`, que ya mockea tauri en `:6-10`).
- **#3 (low).** Resuelto. El hint se ancla a L, igual que el de `focus-terminal` (`src/components/settings/KeymapSection.tsx:374-379`).
- **#4 (low).** Resuelto. Task 1.2 pide que `stubDocument` devuelva el element y que se verifique que `terminalMock.focusActive` no se llamó.
- **#5 (low).** Resuelto en el wording del spec ("panel zone's focus target"). El guard que se agregó para no resetear `data-nav-selected` trae un defecto nuevo (ver issue 1).
- **#6 (low).** Resuelto. `interview_answers.docs`, `proposal.md`, `implementation.md` y task 1.7 coinciden: texto en la fila Core de §1.2 y un row NUEVO en §1.6.

**Verificado sin problemas:**
- `zenModeAtom` tiene el campo `open` (`src/stores/zenMode.ts:44-53`). `zenMode.ts` solo importa `jotai`, así que no hay riesgo de import circular desde `shortcuts.ts`.
- `stubDocument` stubea `activeElement: null` (`src/stores/paneShortcuts.test.ts:63`), así que `detectCurrentZone()` cae al atom en los tests sin lanzar.
- `CODE_TO_KEY` sigue siendo inyectivo con `"{": "Quote"` (`src/lib/keymap.ts:36-38`). `eventToKeys` captura `ctrl+{` sin otro cambio (`keymap.ts:107-117`).
- `openspec validate` pasa. Queda solo el warning de longitud del requirement (más de 500 caracteres).

**Issues:**

1. **Medium. El guard "ya estoy en el panel" usa un atom stale y bloquea la acción justo cuando el foco del DOM está fuera de toda zona.** (Artefactos: `implementation.md` § Execution order, paso 3; spec, scenario "Already in the panel zone"; task 1.2b.)
   - `detectCurrentZone()` mira primero `document.activeElement`. Si ese elemento no está dentro de ninguna `[data-focus-zone]`, devuelve el atom guardado (`src/stores/shortcuts.ts:206-214`). Con el atom en `"panel"` y el foco real en otro lado, el handler cree que el foco ya está en el panel y no hace nada.
   - Hay dos flujos realistas donde pasa:
     - **Command palette.** `handleSelect` hace `setOpen(false)` y llama al handler de forma síncrona mientras el input del palette sigue montado y con foco (`src/components/command/CommandPalette.tsx:155-158`). Ese input está fuera de toda zona. Si el usuario abrió el palette estando en el panel, el atom vale `"panel"`, el guard corta, el palette se desmonta y el foco queda en `<body>`. "Focus Right Panel" desde el palette deja al usuario sin foco. Round 1 había verificado que este camino funcionaba; esta edición lo rompe.
     - **TopBar.** `handleOpenPanel` pone `setFocusZone("panel")` sin mover el foco del DOM (`src/components/layout/TopBar.tsx:383-401`). Si el foco quedó en el botón de la TopBar, o en `<body>`, `Ctrl+{` no hace nada justo cuando el usuario lo necesita. Lo mismo ocurre si un `Ctrl+W` en el panel desmonta el elemento enfocado (`shortcuts.ts:424-441`): el atom sigue en `"panel"` y el foco cae a `<body>`.
   - Fix:
     - Que el guard use la verdad del DOM: `panelEl.contains(document.activeElement)` sobre el `[data-focus-zone='panel']` que ya se consulta. No hay que caer al atom.
     - Reescribir el GIVEN del scenario como "DOM focus is inside the panel zone".
     - Que el test de 1.2b stubee `activeElement` con un `closest` que matchee `panel`.
     - Agregar un caso: atom en `"panel"` y `activeElement` fuera de toda zona, y la acción enfoca el panel.

2. **Medium. El guard de Zen cubre solo uno de los tres overlays de pantalla completa.** (Artefactos: `implementation.md` § Execution order, paso 3; spec, scenario "Panel covered by Zen mode"; task 1.2b.)
   - `GitFullView` muestra un overlay `fixed inset-0` en tres casos: `conflictsZenOpenAtom` (`src/components/zen/ZenMode.tsx:153-161`), `prZenAtom` (`:163-166`) y `zenModeAtom.open`.
   - El código ya tiene una definición canónica de "Zen abierto": `zenState.open || conflictsZen || prZen !== null` (`src/hooks/useKeyboardShortcuts.ts:53`). El plan solo chequea `zenModeAtom.open`.
   - Ninguno de esos overlays lleva `data-slot="dialog-content"`, así que el dispatcher no se detiene (`useKeyboardShortcuts.ts:261-262`). Con el PR full view o la vista de conflictos abiertos, `Ctrl+{` pasa el guard y hace `focusZone("panel")` sobre el panel tapado. Es el mismo defecto que round 2 #1 resolvió para fullscreen.
   - Fix: usar la misma condición de tres partes en el guard, en el scenario y en task 1.2b. `prZenAtom` y `conflictsZenOpenAtom` son atoms escribibles, así que se pueden testear igual.

3. **Low. La walk no cubre Zen.** Task 2.5 cubre panel cerrado y fullscreen. Zen (y, con el issue 2, conflicts y PR full view) queda solo en tests unitarios con stub. Basta con sumar "or a Zen/PR full view is open" a 2.5.

4. **Low. El requirement es demasiado largo.** `openspec validate` avisa que pasa de 500 caracteres. Las condiciones de visibilidad (fullscreen, Zen, ya en el panel) ya están en scenarios. Conviene recortar el párrafo del requirement a la regla general y dejar las excepciones en los scenarios.

VERDICT: REVISE
