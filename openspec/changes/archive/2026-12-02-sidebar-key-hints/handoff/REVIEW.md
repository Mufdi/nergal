## Adversarial (opus)

### Important
- [src/components/layout/Sidebar.tsx:193] Solo `ArrowUp`, `ArrowDown` y `Enter` arman la tira. `ArrowLeft` y `ArrowRight` no la arman. — El spec dice "an arrow or `Enter` key press inside the sidebar zone". Ahí `←`/`→` son uso de teclado válido. — Escenario: el user hace clic en el header de un workspace y la zona pasa a `sidebar`. Luego pulsa `→` para expandirlo y `←` para colapsarlo. La tira no aparece. Corregir el código (agregar `ArrowLeft`/`ArrowRight`) o restringir el texto del spec y de `docs/design.md` a `↑`/`↓`.

### Nits (max 5)
- [openspec/changes/sidebar-key-hints/specs/sidebar-key-hints/spec.md:2] El spec, `implementation.md` y la tarea 2.3 `[x]` nombran un "focus-sidebar shortcut". Ese atajo no existe en el registry (`src/stores/shortcuts.ts`). Las únicas entradas con señal son el walk `focusZone()` (`shortcuts.ts:221-224`) y el jump (`Sidebar.tsx:563`). Hay que quitar esa mención de los tres artefactos.
- [src/lib/sidebarHints.test.ts:205-211] La tarea 1.1 `[x]` dice que hay un caso para el "keyboard jump". El test no tiene esa fila, solo comparte entradas con la fila de `Alt+←`. El cableado real (`Sidebar.tsx:563`) tampoco aparece en el walk 4.6, que solo prueba `Alt+←`. Sugerencia: agregar al walk 4.6 un paso con `Ctrl+Shift+1` desde el terminal.
- [src/components/layout/Sidebar.tsx:107-109] El `ResizeObserver` llama `setCardWidth` en cada frame de un arrastre del splitter, aunque la tira esté oculta. Cada llamada re-renderiza todo `Sidebar`, con `WorkspacesView` y `TasksIsland`, que no están memoizados. Con muchas sesiones el arrastre puede trabarse. No lo medí. Sugerencia: calcular el modo dentro del callback y guardar solo `"full" | "keys" | "hidden"`.
- [docs/patterns.md:227-230] El texto define los hint bars como "a standing key legend… sticky bottom". La variante del sidebar, que se monta solo tras usar el teclado, solo está documentada en `docs/design.md`. Además `docs/design.md:306-307` sigue diciendo "strip for git panel views". Falta una referencia cruzada en `patterns.md` y corregir la frase de alcance.
- [src/lib/sidebarHints.ts:14,346] `DEFAULT_LEADER` repite el literal `"ctrl+space"`, que ya aparece en línea en 6 sitios. Usa `||` donde el resto del código usa `??`. Si el user deja el `leader` vacío, el chip igual muestra `Ctrl+Space` para un chord que ya no se puede usar.

### Verdict
PASS with Important findings
