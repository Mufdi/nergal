## Adversarial (opus)

### Important
- [docs/shortcuts.md:16] La capa Core dice "Effectively closed — don't add here", y la Promotion rule (`:21-25`) exige que todo atajo nazca en el leader. — El cambio agrega `Ctrl+{` a Core. Solo `docs/patterns.md:51` lo declara excepción deliberada, y el proposal deja `shortcuts.md` sin tocar a propósito. Los dos docs de reglas se contradicen. — Escenario: CLAUDE.md manda leer `docs/shortcuts.md` antes de tocar un binding. El próximo builder o reviewer lo lee, ve una violación de la regla y propone mover o quitar `Ctrl+{`. Además, `Ctrl+Ñ` tampoco figura ahí como excepción de Core.
- [openspec/specs/keyboard-shortcuts/spec.md:46] El requirement "Navigation shortcuts" enumera todos los atajos de navegación (`Ctrl+Ñ`, `Ctrl+}`, `Alt+←/→`…). El delta solo hace ADD de un requirement aparte y no hace MODIFY de esa lista. — Después del archive, la lista canónica omite `Ctrl+{` y queda incompleta frente al código. Pasa lo mismo en `:354`, que habla de "helper hints under both rows" (leader y focus-terminal). Ahora `KeymapSection.tsx:374` agrega un tercer hint. — Escenario: alguien consulta la spec para saber qué atajos de navegación existen y no encuentra `Ctrl+{`.

Conformidad con la spec: los 10 escenarios del delta tienen path de implementación (`src/stores/shortcuts.ts:249-258`, `:492`, `src/lib/keymap.ts:32`) y un test (`paneShortcuts.test.ts:307-391`, `keymap.test.ts:152-177`, `shortcuts.test.ts:56-72`). No falta ninguna fila.

### Nits (max 5)
- [src/lib/zenCover.ts:4] `prZen: unknown` no aporta tipo. Cualquier valor no `null` cuenta como "covering", también `undefined`. Conviene usar `PrZenTarget | null`.
- [src/components/settings/KeymapSection.tsx:376] El hint dice "{ on Spanish/LatAm layouts". En es-ES esa tecla escribe la tilde muerta ´ y `{` solo sale con AltGr. El comentario de `keymap.ts:31` sí lo dice bien, pero el copy no coincide con él.
- [src/stores/shortcuts.ts:256] Con un tab plan/spec, el `AnnotationsDrawer` es hermano de la card y queda fuera de `[data-focus-zone='panel']` (`RightPanel.tsx:242-249`). Si el foco está en el drawer, `Ctrl+{` lo mueve a la card y reinicia `data-nav-selected` en la primera fila. Para el usuario, ya estaba "en el panel".
- [openspec/changes/focus-right-panel-shortcut/tasks.md:16] La tarea 2.2 (clippy, test, rustfmt) sigue sin marcar, aunque el cambio no toca Rust. Hay que correrla o marcarla como no aplicable antes del archive. Los walks 2.4-2.6 también siguen abiertos.
- [src/components/settings/KeymapSection.tsx:374] El hint "Bound to the physical key…" sigue visible después de un rebind a `ctrl+shift+j`, y ya no describe el binding activo. Es el mismo patrón que ya tiene `focus-terminal`, así que es un detalle menor y heredado.

### Verdict
PASS with Important findings
