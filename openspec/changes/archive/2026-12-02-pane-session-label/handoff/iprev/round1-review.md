Revisé los artefactos del change contra el código. Encontré 9 problemas: ninguno es critical ni high, 3 son medium y bloquean la aprobación, y 6 son low.

1. **medium: el plan no fija qué elemento recibe el tooltip, y eso puede desviar el teclado fuera del terminal.** (design.md D5, implementation.md paso 3, tasks 3.2.)
   - Base-ui `TooltipTrigger`, usado sin `render`, dibuja su propio `<button>` (`docs/design.md:356-361`, `src/components/ui/tooltip.tsx:22-24`).
   - El `onMouseDown` del wrapper llama a `terminalService.focusActive()` (`TerminalPane.tsx:134-142`). Si el trigger es ese button, el navegador lo enfoca después del handler y le quita el foco al textarea oculto del terminal.
   - Consecuencia: lo que el user escribe ya no llega al PTY, y Space o Enter "presionan" el trigger. Esto rompe la regla "a mouse down anywhere inside a pane ... give keyboard focus to its terminal" (`openspec/specs/session-panes/spec.md:272`).
   - D5 dice "render-prop form", pero la regla de §3.7 está escrita para buttons, y ni el paso 3 ni la tarea 3.2 piden el elemento concreto.
   - Fix: escribir `<TooltipTrigger render={<span className="min-w-0 truncate" />}>{name}</TooltipTrigger>` (la forma que ya usa `TopBar.tsx:589-591`) y prohibir la forma con children.

2. **medium: el paso de walk que el diseño promete para la mitigación no existe en tasks.md.** (design.md Risks, primer ítem, y implementation.md Risks.)
   - El diseño dice "Mitigation: walk check that clicking the label focuses the pane", pero ninguna tarea entre 4.5 y 4.9 lo cubre.
   - Hace falta un paso así: "con el pane 1 enfocado, clic sobre el label del pane 2 → `focusedIndex` es 1 y lo que se escribe llega a `s2`". Es la única forma de detectar el punto 1, porque vitest no tiene jsdom.

3. **medium: con el glow activado, el label no corta el borde.** (design.md D1, "uses `bg-terminal-surface` to hide the border line behind it".)
   - Con `data-panel-glow="on"`, el frame enfocado lleva el anillo `box-shadow: 0 0 0 1px var(--primary)` más un glow de hasta 28px, todo por fuera del borde (`src/styles/globals.css:785-791`).
   - El label empieza en `top-0` del wrapper, que coincide con el borde exterior del frame. Así que solo tapa el `border-2` interior: el anillo de 1px y el glow siguen visibles sobre el label en el pane enfocado.
   - Ninguna tarea de walk ni de screenshot pide probar con el glow activado.
   - Fix: decidir y documentar qué pasa con el label en ese modo, y agregar "glow on, pane enfocado" a 3.1 y a un paso de walk.

4. **low: tasks.md no menciona el escenario agregado "Fullscreen with two panes keeps the label".**
   - En la práctica lo cubre el test `paneFrameDrawn(true, true) === true` de 2.1, pero la tarea 1.1 no lo nombra y 2.1 solo nombra el escenario modificado del mismo nombre.
   - Para que la correspondencia entre escenario y test se pueda rastrear, conviene nombrarlo en 1.1 o 2.1 junto con ese caso.

5. **low: el radio de borde que cita el diseño es incorrecto.** design.md D1 dice que `left-3` (12px) "clears the 8px corner radius". En este repo `rounded-lg` es `--radius-lg: var(--radius)` = `0.375rem` = 6px (`src/styles/globals.css:56,623`). La conclusión sigue en pie; solo hay que corregir el dato.

6. **low: la firma de `paneShowsAccent(...)` no está definida.** design.md D4 y tasks 3.2 la dejan como `...`.
   - Debería ser `{ focused, zoneFocused, pulseEnabled, pulsing }`, y `paneFrameClass` debería llamarla con esos mismos campos (`paneFrameClass.ts:11-12`).
   - Así el borde y el label no se pueden separar porque se le pasaron argumentos distintos a cada uno.

7. **low: el cambio de color del label será brusco.** El borde anima `border-color` durante 200ms (`globals.css:707-710`), y con el pulse activado el accent se enciende y se apaga. Sin `transition-colors`, el texto del label cambia de golpe mientras el borde hace fade. Basta con agregar `transition-colors duration-200` a la lista de clases del paso 3.

8. **low: el texto puede quedar 0.5px más alto que la caja.** El label mide `h-4` (16px) con `text-[11px]` y sin `leading-*`, así que hereda el line-height del body (alrededor de 16.5px). Agregar `leading-4` (o `leading-none`) a las clases del paso 3.

9. **low: la tarea 3.1 está en un orden extraño y no tiene ejecutor.**
   - Es un "Screenshot check" que aparece antes de la tarea 3.2, que es la que crea el label.
   - No dice quién la hace ni cómo, siendo una app Tauri. Debería ir después de 3.2 y nombrar la herramienta, o fusionarse con los pasos de walk.
   - Además, este worktree no tiene `node_modules`: 4.2 y 4.3 necesitan `pnpm install` antes de correr.

Lo que sí revisé y está bien:
- `data-pane-id` solo se usa en `TerminalPane.tsx:133`. `measurePaneCapacity` lee `[data-pane-row]` y `[data-panel]` (`paneRoom.ts:5-7`), así que mover `data-pane-id` al wrapper no rompe a quienes lo usan.
- El canvas y el textarea se agregan dentro del host (`terminalService.ts:356,554,580`), así que el `z-10` del label solo compite con elementos que están dentro del pane.
- El host empieza en el px 18 (2 de borde más 16 de padding), debajo del label de 16px, así que no tapa la primera fila del terminal.
- `PANE_FRAME_PX = 20` es solo horizontal (`paneLayout.ts:26,209`), así que el ancho mínimo de pane no cambia.
- El delay 0 global del tooltip está confirmado en `main.tsx:26`.
- `session` viene de `workspacesAtom` (`TerminalPane.tsx:44-48`), así que el label sigue los renames en vivo.
- El texto modificado del requisito saca correctamente "padding" de la lista "same as before".

VERDICT: REVISE
