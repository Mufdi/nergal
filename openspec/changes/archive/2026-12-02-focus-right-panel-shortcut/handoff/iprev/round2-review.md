## Review round 2: `focus-right-panel-shortcut` (FRI-648)

**Estado de los issues de round 1:**
- **#1 (medium).** Resuelto. Task 1.2 ahora verifica el `focus` del stub y que `expandRightPanelAtom`, `toggleRightPanelAtom` y `activePanelViewAtom` no cambien. El spec lo refleja.
- **#2 (low).** Resuelto en el contenido. El test va en el archivo equivocado (ver issue 2).
- **#3 (low).** Resuelto. `patterns.md` §1.2 nombra `Ctrl+{` como excepción hermana de `Ctrl+Ñ`, con la tecla física y `code: Quote`.
- **#4 (low).** Resuelto con el hint en `KeymapSection` y el risk documentado. El copy del hint tiene un problema (issue 3).
- **#5 (low).** Resuelto. El WHY comment de `implementation.md` § Files to touch es neutral es-ES/LatAm.
- **#6 (low).** Resuelto. `proposal.md`, `implementation.md` y task 1.7 dicen lo mismo.
- **#7 (low).** Resuelto. `round1-review.md` contiene la review real.

**Lo que verifiqué contra el código sin encontrar problemas:**
- **Parser.** `parseKeys("ctrl+{")` funciona, porque `split("+")` no choca con `{` (`src/lib/keymap.ts:72-74`).
- **Badges.** `formatKeyParts` y el `Kbd` muestran `{` sin cambios (`keymap.ts:161`, `src/components/ui/kbd.tsx:80`).
- **Config.** El override se guarda como string en `HashMap<String,String>` (`src-tauri/src/config.rs:193`), sin validación del lado Rust.
- **Dispatcher.** El match exige `e.shiftKey === parsed.shift` (`src/hooks/useKeyboardShortcuts.ts:322-326`). En LatAm `{` no lleva Shift, así que matchea. En es-ES, Ctrl+Quote sin AltGr también matchea por `code`.
- **Validación.** `openspec validate` pasa.

**Issues:**

1. **Medium. Con el terminal en fullscreen, el foco va a un panel invisible y el input deja de llegar al PTY.**
   - En fullscreen (`Ctrl+Enter`), el terminal pasa a `fixed inset-0 z-[60]` (`src/components/layout/Workspace.tsx:393-398`). El handler de `fullscreen-terminal` no colapsa el right panel (`src/stores/shortcuts.ts:741-747`), así que `RightPanel` sigue montado con `data-focus-zone="panel"` (`src/components/layout/RightPanel.tsx:194`, `:256`, `:288`).
   - El guard del plan (`implementation.md` § Execution order, paso 3) solo pregunta si existe `[data-focus-zone='panel']`. En fullscreen pasa el guard, y `focusZone("panel")` hace blur del textarea del terminal y enfoca el panel tapado (`shortcuts.ts:229-234`).
   - Consecuencia: el usuario ve el terminal, pero lo que escribe no llega al agente. Las teclas de la zona panel actúan sin que se vean: `Ctrl+W` cierra un tab del panel (`closeCurrentTab`, `shortcuts.ts:427-441`) y las flechas hacen scroll (`RightPanel.tsx:153-178`).
   - Zen mode (`src/components/zen/ZenMode.tsx:155`, `:166`, `:198`, overlay `fixed inset-0`, sin `data-slot="dialog-content"`) tiene el mismo patrón con menor impacto.
   - `Alt+→` ya arrastra este defecto vía `getVisibleZones` (`shortcuts.ts:200-204`). Pero este handler es código nuevo y el spec promete "with the right panel open". En fullscreen el panel no está abierto para el usuario.
   - Fix: sumar `!store().get(terminalFullscreenAtom)` al guard, más un escenario en el spec y un caso en task 1.2. No contradice la decisión del interview: el panel tapado no es un "panel open".

2. **Low. El test de `resolvedShortcutsAtom` está asignado al archivo equivocado.**
   - Task 1.1 lo pone en `src/lib/keymap.test.ts`. Ese archivo importa solo `@/lib/keymap` y no mockea `@/lib/tauri` (`keymap.test.ts:1-10`).
   - `resolvedShortcutsAtom` vive en `src/stores/shortcuts.ts:894-901`, y ese módulo necesita el mock de tauri (`src/stores/shortcuts.test.ts:3-10`).
   - El test además tiene que escribir `configAtom.keymap_overrides` en el `appStore` compartido y restaurarlo después.
   - Hay que moverlo a task 1.3 (`shortcuts.test.ts`).

3. **Low. El hint no se entiende en US y no coincide con el hint hermano.**
   - Task 1.6 e `implementation.md` piden un hint que nombre "the physical key right of Ñ, `'` on US layouts". En un teclado US no hay Ñ, así que la referencia no sirve justo donde el badge `{` confunde.
   - El hint de `focus-terminal` se ancla a L (`src/components/settings/KeymapSection.tsx:376`: "right of L (Ñ on Spanish layouts, ; elsewhere)").
   - Usar el mismo ancla: "two keys right of L (`{` on Spanish/LatAm layouts, `'` elsewhere)".

4. **Low. Task 1.2 no se puede escribir tal como está el helper.**
   - El `element` de `stubDocument` es local a la función y no se devuelve (`src/stores/paneShortcuts.test.ts:54-70`). Verificar "calls the stub element's `focus`" exige que `stubDocument` lo retorne.
   - En el caso cerrado, "no element receives focus" también debería verificar que `terminalMock.focusActive` no se llamó. Así se detecta un handler que cae en `focusZone("terminal")`.
   - Hay que agregar ambos puntos a la task.

5. **Low. El spec dice que el panel recibe el foco, pero el código enfoca otra cosa en algunos casos.**
   - El escenario "Focus the panel from the terminal" dice "the panel element receives DOM focus". `focusZone` enfoca `[data-nav-container]` si existe y solo cae al contenedor del panel si no (`shortcuts.ts:233`).
   - Además resetea `data-nav-selected` al primer item (`:235-243`). Repetir `Ctrl+{` estando ya en el panel (por ejemplo, con un `[data-nav-container]` dentro) devuelve el cursor de la lista al primer row.
   - Si se quiere evitarlo, hay que cortar antes cuando `detectCurrentZone() === "panel"` (`shortcuts.ts:206-214`). Si se acepta, el spec debe decir "the panel zone's focus target".

6. **Low. La instrucción sobre §1.6 se puede leer de dos formas.**
   - `interview_answers.docs` dice "add a row to docs/patterns.md section 1". Task 1.7 dice "§1.6 'Between modules' gets one line".
   - "Between modules" es un row de tabla (`docs/patterns.md` §1.6). No queda claro si es un row nuevo para `Ctrl+{`, que sería lo coherente con "add a row", o texto agregado a la celda de `Alt+←/→`.
   - Hay que decir cuál.

VERDICT: REVISE
