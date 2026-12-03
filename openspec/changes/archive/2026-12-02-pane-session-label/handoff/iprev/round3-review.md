Revisé la ronda 3 contra el código. Los 4 problemas de la ronda 2 quedaron resueltos y no encontré defectos que bloqueen. Quedan 3 problemas low.

**Estado de la ronda 2**

1. **Tooltip oculto en fullscreen con 2 o más panes: resuelto.**
   - En fullscreen, el contenedor del terminal es `fixed inset-0 z-[60]` (`src/components/layout/Workspace.tsx:394-395`).
   - Hoy el Positioner del tooltip está fijo en `isolate z-50` (`src/components/ui/tooltip.tsx:46`).
   - La nueva prop `positionerClassName` con `z-[70]` (design.md D5, task 3.1) va por portal a `body`. Ahí 70 queda sobre 60 en el stacking context raíz.
   - El walk 4.12 cubre el caso.
2. **Cita "exactly as TopBar": resuelto.** Ahora dice "the same render-prop span … with `{name}` as children", con el snippet explícito.
3. **Label 1px fuera del frame con el glow apagado: resuelto.**
   - Ahora es `top-0` por default y `top: -1px` solo con `:root[data-panel-glow="on"] [data-pane-label]`.
   - Eso coincide con `interview_answers.label_style`.
   - El atributo se pone en `documentElement` (`src/App.tsx:208`), así que el selector `:root[...]` sí matchea.
4. **Líneas corridas: resuelto.** `TerminalPane.tsx:128-143` (root), `:144` (host) y `TopBar.tsx:580` ahora calzan con el código.

**Problemas nuevos**

1. **low: el plan no dice en qué capa de CSS va la regla del glow, y en `@layer base` no surte efecto.** (implementation.md paso 3, task 3.1.)
   - El label lleva la utilidad `top-0`, que Tailwind v4 emite en `@layer utilities`.
   - La regla `top: -1px` solo gana si queda **fuera de toda capa**, como las reglas de glow vecinas (`src/styles/globals.css:785-798`, después del `@layer base` que abre en `:630`). Una regla sin capa le gana a cualquier capa, sin importar la especificidad.
   - Si alguien la pone dentro de `@layer base`, gana `top-0` y el anillo de 1px se ve detrás del label con el glow encendido.
   - El walk 4.11 lo detectaría, pero sale más barato fijarlo en el plan.
   - Fix: escribir "unlayered, next to the panel-glow rules at `globals.css:785`".
2. **low: no queda claro si `positionerClassName` reemplaza las clases por default o se combina con ellas.** (design.md D5: "defaulting to the current classes".)
   - Si las reemplaza, el label pierde `isolate`. No cambia el resultado: un Positioner posicionado con z-index ya crea su propio stacking context.
   - Fix: decir `cn("isolate z-50", positionerClassName)`. tailwind-merge resuelve `z-[70]` y no cambia nada para los demás consumidores.
3. **low: la numeración de tasks está desordenada.** La 4.12 aparece antes que la 4.10 y la 4.11 en `tasks.md`. Es cosmético, pero las herramientas que validan `[x]` en orden pueden confundirse.

**Verificado sin problemas**

- **La altura del terminal se ajusta sola.** `fit`/`computeLayout` miden el `getBoundingClientRect()` del host (`terminalService.ts:1433-1436,1489-1493`), así que el `pt-4` se descuenta sin más cambios. `PANE_FRAME_PX` solo afecta el ancho (`paneLayout.ts:26,209`).
- **El selector de Quake sigue funcionando.** `.quake-enter ~ * .nergal-panel-focus` (`globals.css:1087-1091`) es un selector de descendiente y sigue matcheando con el wrapper nuevo.
- **Los panes ocultos en fullscreen no dibujan su label.** El `display:none !important` se aplica sobre `[data-panel]` (`globals.css:1145-1147`), por encima del wrapper.
- **El delay 0 ya existe.** Hay un `TooltipProvider delay={0}` en la raíz (`src/main.tsx:26`), así que no hace falta un override local.
- **Los tests cubren cada escenario.** Los helpers puros cubren visibilidad, tono, `paneFrameDrawn` y `paneShowsAccent`. La clase pineada pasa de `p-2` a `px-2 pb-2 pt-4` (`paneFrameClass.test.ts:16-29`). El split, el rename, la truncación, el tooltip en fullscreen, el clic en el label y el glow quedan en los walks 4.5 a 4.12.
- **El requisito MODIFIED copia el actual.** Mantiene todos los escenarios de "One pane looks and behaves as today" (`openspec/specs/session-panes/spec.md:311-348`) y cambia solo el padding y el label.
- **No hay superficie de inyección.** El nombre se renderiza como texto de React, no hay escrituras al PTY ni cambios de backend, y revertirlo no tiene costo.

VERDICT: APPROVED
