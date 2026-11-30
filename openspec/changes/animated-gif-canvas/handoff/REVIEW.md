## Frontend review

Alcance: `git diff main...HEAD -- src/`. `npx tsc --noEmit` pasa sin errores. No se encontraron leaks de `ImageBitmap` ni de timers en eviction, hide, dispose o decode fallido. Los hallazgos son los siguientes.

### Important

1. `src/components/terminal/terminalService.ts:1574` y `src/components/terminal/gifPlayer.ts:36`: un flag `shown` en false no se recupera con un draw.
   - Defecto: `isAnimationVisible` exige `windowShown().isShown()`, así que el tick cae en `shouldRun` false y el timer muere.
   - Contradice `design.md` (Decision 3), que dice "every normal draw also starts the player". `drawImageRuns` no mira `shown` y vuelve a llamar `start`, pero el tick siguiente se detiene otra vez.
   - Escenario: WebKitGTK deja `document.hidden` en true tras el deiconify. Si Tauri no emite `onFocusChanged` ni `onResized` (ventana restaurada sin foco, o Wayland), el GIF queda congelado hasta el próximo evento.
   - Fix: en el tick, cuando `shown` es false, consultar `getCurrentWindow().isMinimized()` una vez y corregir el flag si responde false. Otra opción es que `drawImageRuns` revalide el flag con esa consulta, con un throttle.

2. `src/components/terminal/gifClock.ts:5` y `src/components/terminal/gifPlayer.ts:32`: no hay límite de frecuencia por frame.
   - Defecto: `normalizeDelay` solo reemplaza los delays de 10 ms o menos. Un GIF con delay de 20 ms repinta a 50 Hz.
   - Cada tick ejecuta `paintRow` completo (fondo, texto y `drawImage` escalado) por cada fila cubierta.
   - Escenario: un GIF de 40 filas a 50 Hz hace unas 2000 llamadas a `paintRow` por segundo. Dos GIFs visibles duplican el costo, y cada timer repinta por separado sin coalescing.
   - Fix: subir el piso a unos 33 ms (30 Hz). Idealmente, agrupar los ticks que vencen en el mismo frame con un único `requestAnimationFrame`.

### Nit

3. `src/components/terminal/terminalService.ts:1544` y `src/components/terminal/terminalService.ts:1572`: con la ventana minimizada, cada `applyUpdate` redibuja y llama `start`.
   - `drawImageRuns` no mira `windowShown`. Por eso cada actualización de grid con salida en streaming arma un timer que despierta, ve `shouldRun` false y muere.
   - El costo está acotado por la tasa de updates. Fix: chequear `windowShown().isShown()` antes de `animations.start`.

4. `src/components/terminal/windowShown.ts:35`: las respuestas de `isMinimized()` pueden llegar fuera de orden.
   - `onResized` dispara muchas veces durante un resize. Una respuesta vieja con `minimized` true que llegue tarde deja `shown` en false.
   - El caso es poco probable porque el IPC suele ser ordenado. Fix: descartar respuestas con un contador de secuencia.

5. `src/components/terminal/windowShown.ts:35`: `onResized` llama a `isMinimized()` por cada evento, y arrastrar el borde dispara docenas de IPC.
   - Fix: filtrar con un debounce corto, o ignorar el evento si `shown` ya es true.

6. `src/components/terminal/terminalService.ts:156` y `src/components/terminal/terminalService.ts:162`: el registro de `onFocusChanged` y `onResized` no maneja el rechazo.
   - Si `getCurrentWindow()` o el registro fallan, la promise rechazada de `handles` no tiene `catch` hasta el teardown, que nunca ocurre.
   - Resultado: un `unhandledrejection` y el fallback queda inactivo sin aviso. Fix: añadir `.catch` al registrar.

7. `src/components/terminal/gifPlayer.ts:30` y `src/components/terminal/terminalService.ts:1572`: una excepción en `shouldRun` o en `onFrame` corta el loop sin dejar rastro.
   - Si `windowShown()` lanza (por ejemplo, `getCurrentWindow` falla en la primera llamada), el tick termina con `timer` null.
   - Se recupera en el próximo draw, así que el efecto es leve. Fix: capturar y loguear con `console.warn`.
