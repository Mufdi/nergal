Revisé la ronda 2 contra el código. Los 9 problemas de la ronda 1 quedaron resueltos. Hay 1 defecto nuevo medium que bloquea y 3 low.

**Estado de la ronda 1**
1. Tooltip con `<button>` que roba el foco: resuelto. D5, implementation paso 3 y task 3.1 piden el `render={<span …/>}` y prohíben la forma con children. Lo confirmé en el código de base-ui 1.4.1 (`node_modules/@base-ui/react/tooltip/trigger/TooltipTrigger.js:114-123`): con `render` de span no agrega `tabIndex` ni `role`, y no usa `useButton`. El span sigue sin poder recibir foco y el `onMouseDown` del wrapper sigue el mismo camino que un clic en el padding.
2. Paso de walk para el clic en el label: resuelto (4.10).
3. Glow: resuelto en lo que se pidió (D1, `-top-px`, 4.11). Pero `-top-px` trae el problema 3 de abajo.
4. Escenario "Fullscreen with two panes keeps the label" nombrado en 1.1: resuelto.
5. Radio de 6px: resuelto (`globals.css:56,623`).
6. Firma de `paneShowsAccent`: resuelto.
7. `transition-colors duration-200`: resuelto (coincide con `globals.css:708`).
8. `leading-4`: resuelto.
9. Orden de tasks y `pnpm install`: resuelto (task 4.0, y se quitó el screenshot check).

**Problemas nuevos**

1. **medium: con 2 o más panes en fullscreen, el tooltip del nombre queda oculto detrás del contenedor.** (design.md D5; spec ADDED "Pane session label", escenarios "Long name truncates" y "Fullscreen with two panes keeps the label".)
   - En fullscreen, el contenedor del terminal pasa a `fixed inset-0 z-[60] overflow-hidden bg-terminal-surface p-2` (`src/components/layout/Workspace.tsx:394-395`).
   - `TooltipContent` va por portal a `body`, con el Positioner fijo en `isolate z-50` (`src/components/ui/tooltip.tsx:40-46`). Además, la `className` de `TooltipContent` se aplica al Popup y no al Positioner.
   - Resultado: z-50 queda debajo de z-60 y el contenedor cubre todo el viewport. En fullscreen con 2 panes, el label se ve (la spec lo exige) pero un nombre truncado no se puede leer completo. Eso incumple la frase "show in full in a tooltip" del requisito.
   - El walk 4.9 no prueba fullscreen, así que no lo detectaría.
   - Fix (elegir uno y dejarlo en design.md):
     - (a) Agregar a `TooltipContent` una prop para la clase del Positioner (o subir su z-index) y usar `z-[70]` en el label.
     - (b) Aceptarlo de forma explícita, sacar el tooltip de la promesa del requisito para el fullscreen con varios panes y agregar el caso al walk.

2. **low: "exactly as `TopBar.tsx:589-591`" no es literal.** (design.md D5 e implementation.md paso 3.)
   - TopBar usa la forma cerrada `<TooltipTrigger render={<span …/>} />`, sin children (`src/components/layout/TopBar.tsx:589-591`). El plan usa `render` más `{name}` como children.
   - La forma del plan funciona, porque base-ui pasa los children al elemento de `render`. Pero "exactly" puede llevar a cerrar el tag y perder el nombre.
   - Fix: decir "el mismo render-prop span que TopBar, con `{name}` como children".

3. **low: con el glow apagado (el default), el label sobresale 1px fuera del frame en cada pane.** (design.md D1, "stays inside the pane bounds except for 1px"; interview_answers.label_style "inside the pane bounds".)
   - `panel_glow` es `false` por default (`src/stores/config.ts:21`). Sin glow, el anillo de 1px que `-top-px` debía tapar no existe, y el label pinta una franja de 1px de `bg-terminal-surface` sobre `bg-background`, encima del borde.
   - En el tema claro es `#ffffff` sobre `#ebebed` (`globals.css:117,159`), y aparece en todos los panes todo el tiempo, no solo en el enfocado con glow.
   - Esto contradice "inside the pane bounds" de la respuesta fijada.
   - Fix: `top-0` por default y `-top-px` solo con `:root[data-panel-glow="on"]` (por ejemplo, una regla CSS sobre un `data-pane-label`). O agregar al walk 4.11 un chequeo con el glow apagado en el tema claro.

4. **low: algunas citas de líneas en "Verified codebase facts" están corridas.** (implementation.md.)
   - El root div de `TerminalPane` está en `TerminalPane.tsx:128-143`, no en `:134-151`.
   - El host está en `:144`, no en `:152`.
   - El uso de `SessionIndicator` en TopBar está en `:580`, no en `:581`.
   - Solo afectan la trazabilidad, no el comportamiento.

**Verificado sin problemas**
- `data-pane-id` solo aparece en `TerminalPane.tsx:133`, así que moverlo al wrapper no rompe nada.
- Los panes ocultos en fullscreen usan `display: none !important` (`globals.css:1145-1147`), así que su label no se dibuja.
- El z-index del label (z-10) no compite con overlays del área central: Quake es `z-[45]` (`QuakeTerminal.tsx:178`) y no hay overlays con z ≤ 10 sobre los panes.
- `ResizablePanel` es `overflow: visible` (`ui/resizable.tsx:36`), así que el `-top-px` no se recorta. En fullscreen, el `p-2` del contenedor deja espacio.
- La geometría cierra: el label ocupa de -1 a 15px y el host empieza en 18px. `PANE_FRAME_PX` solo cuenta el ancho (`paneLayout.ts:26,209`).
- `SessionIndicator` ya lleva `shrink-0`, y los íconos check/x de 12px caben en `h-4` (`SessionIndicator.tsx:54-62`).
- `max-w-[calc(100%-1.5rem)]` ya se usa en el repo (`ui/dialog.tsx`, `ui/tabs.tsx`).
- El nombre se renderiza como texto de React: no hay superficie de inyección ni escrituras al PTY.
- Es un cambio solo de frontend, así que revertirlo no tiene costo.
- La cobertura de tests calza con vitest sin jsdom: los helpers puros cubren tono, visibilidad y el frame dibujado; el split, el rename, la truncación y el clic en el label van al walk.

VERDICT: REVISE
