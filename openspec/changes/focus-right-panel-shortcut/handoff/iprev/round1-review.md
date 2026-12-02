## Review: `focus-right-panel-shortcut` (FRI-648)

**Verificado contra el código (sin hallazgos):**
- **Guard del panel.** Es correcto. Con el panel colapsado, `RightPanel` renderiza un `div` sin `data-focus-zone` (`src/components/layout/RightPanel.tsx:180-186`). Las tres ramas abiertas sí lo llevan (`:194`, `:256`, `:288`). `focusZone` escribe el atom antes de su early return (`src/stores/shortcuts.ts:216-220`), así que el guard tiene que ir antes, como dice el plan.
- **PTY.** No llega ningún input al PTY. El dispatcher hace `preventDefault` y `stopPropagation` antes del handler (`src/hooks/useKeyboardShortcuts.ts:383-385`). Sin `scope`, `shouldYieldToAgent` no cede la tecla (`:375-382`). Con el panel cerrado, Ctrl+Quote se consume y no hace nada: no se envía ESC ni `'` al agente.
- **Quake.** No hay colisión. El dual-match de quake corre antes del loop del registry y solo acepta `e.key === "}"` o Shift+BracketRight (`useKeyboardShortcuts.ts:308-317`). Ctrl+Quote da `{`, `'` o `Dead`, nunca `}`.
- **Keymap.** `CODE_TO_KEY` sigue sin ambigüedad (`src/lib/keymap.ts:36-38`) y ningún override existente puede usar Quote, porque hoy no parsea. `ctrl+shift+j`, el combo del escenario de rebind, está libre en el registry.
- **Tests.** El `stubDocument` de `src/stores/paneShortcuts.test.ts:54-70` alcanza para el camino de `focusZone("panel")`: `querySelectorAll` devuelve `[]` y `focus` es un `vi.fn`.
- **Command palette.** Llama al handler de forma síncrona, sin restaurar el foco al cerrarse (`CommandPalette.tsx:156-159`). Invocar la acción desde el palette no pierde el foco.

**Issues:**

1. **Medium.** Un escenario del spec no tiene test, y el test del caso abierto no prueba el foco real.
   - El escenario "Closed panel is not opened" (`specs/keyboard-shortcuts/spec.md`) exige que "no panel-open signal fires". Task 1.2 solo verifica que `focusZoneAtom` no cambie.
   - Falta verificar que `expandRightPanelAtom`, `toggleRightPanelAtom` y `activePanelViewAtom` quedan iguales. Esas son las señales que abren el panel (`shortcuts.ts:175`, `:194-195`).
   - En el caso abierto, verificar solo el atom pasaría aunque el handler hiciera `s.set(focusZoneAtom, "panel")` sin mover el foco del DOM. Task 1.2 tiene que verificar que se llamó al `element.focus` del stub. En el caso cerrado, que no se llamó.

2. **Low.** El escenario "Rebind in Settings" solo se cubre con el walk 2.6. Se puede automatizar: `validateCombo("ctrl+shift+j", "focus-panel", effective)` da ok, y `resolvedShortcutsAtom` con el override `{ "focus-panel": "ctrl+shift+j" }` da `keys` igual a `ctrl+shift+j` (`shortcuts.ts:894-901`). Falta un sub-task en 1.1 o 1.3.

3. **Low.** La decisión de no tocar `docs/shortcuts.md` deja la policy contradicha.
   - `docs/shortcuts.md:16` dice que la capa Core está "Effectively closed — don't add here". `docs/shortcuts.md:21-25` dice que todo shortcut nuevo "is born in the leader".
   - Como la decisión es fija, el texto nuevo en `docs/patterns.md:51` debe nombrar `Ctrl+{` como excepción deliberada, hermana de `Ctrl+Ñ` (que tampoco figura en esa lista). Si no, el próximo reviewer lo marca como violación.
   - Esa fila usa la notación `Ctrl+{key}` como placeholder (`patterns.md:51`, `shortcuts.md:16`). Un `Ctrl+{` literal se lee como un placeholder truncado. Conviene escribirlo como "`Ctrl+{` (tecla a la derecha de Ñ, `code: Quote`)".

4. **Low.** El label es engañoso en layouts que no son españoles.
   - `formatKeyParts` muestra `{` (`keymap.ts:161`), pero en US esa tecla escribe `'`.
   - `focus-terminal` tiene label adaptativo (`keymap.ts:119-140`) y un hint en Settings (`src/components/settings/KeymapSection.tsx:374-379`). `focus-panel` no tiene ninguno de los dos.
   - La mitigación del plan, "the combo is rebindable", supone que el usuario descubre a qué tecla física corresponde. Basta con un hint análogo en `KeymapSection` o con aceptarlo de forma explícita en Risks.

5. **Low.** El WHY comment de task 1.4 es incorrecto para LatAm. `implementation.md` § "Files to touch" lo describe como "the token names the Spanish-layout AltGr glyph". Eso vale para es-ES; en LatAm `{` es el glyph sin modificador de esa tecla. Debe ser neutral: "tecla a la derecha de Ñ; `{` en layouts es/LatAm".

6. **Low.** Los artefactos no coinciden sobre los docs.
   - `proposal.md` y task 1.6 dicen "add a row to `docs/patterns.md` section 1".
   - `implementation.md` dice editar la fila Core existente de §1.2 y agregar una línea en §1.6 ("Between modules", `patterns.md:114`).
   - Hay que unificar en una sola instrucción.

7. **Low.** `handoff/iprev/round1-review.md` no es una review. Contiene solo un warning de auth del CLI. Si se commitea o se archiva, queda basura en el change. Hay que sobrescribirlo con la review real o borrarlo antes de commitear.

VERDICT: REVISE
