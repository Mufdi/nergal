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

## Adversarial review

Alcance: `git diff main...HEAD` en `src-tauri/src/terminal/image_fetch.rs` y `src/components/terminal/*`. `cargo test image_fetch` pasa. `pnpm test` pasa: 72 archivos, 813 tests.

Sin defectos en el packing ni en el parsing. Los offsets coinciden: header de 9 bytes, count en el offset 9, frames y delays al final. La longitud del body es la misma en backend y frontend: 4 + (w × h × 4 + 4) × N. No hay overflow: el pre-check usa u64 y `checked_mul`. El `image` 0.24.9 siempre compone frames del tamaño del screen, así que el chequeo de dimensiones nunca falla. Los timers se limpian en hide, dispose, evict y decode fallido. No hay acceso a archivos nuevo ni respuestas al PTY.

### Important

1. `src/components/terminal/terminalService.ts:163` y `src/components/terminal/windowShown.ts:52`: un evento de pérdida de foco reactiva la animación con la ventana oculta.
   - Defecto: `onFocusChanged` llama a `query` sin mirar el payload. `query` pone `shown = !minimized` y nada más.
   - Una ventana tapada o en otro workspace no está minimizada. Por eso `isMinimized()` responde false y el flag vuelve a true.
   - `recheck()` tiene el mismo efecto: cualquier draw con el flag en false consulta `isMinimized()` y lo pone en true.
   - Escenario: el usuario maximiza el navegador encima de Nergal. WebKitGTK marca el documento hidden, pero el foco perdido dispara `query`. Claude sigue escribiendo y cada draw llama a `recheck()`. El GIF sigue animando a su tasa en una ventana invisible.
   - Contradice el spec: "WHEN the document becomes hidden THEN no frame timer fires".
   - Fix: en el adaptador de `terminalService.ts`, reenviar `onFocusChanged` solo con `payload === true`. En la dependencia `isMinimized`, responder "oculto" si la ventana está minimizada o no tiene foco (`isFocused()` false). Los tests bloqueados de `windowShown` siguen válidos, porque el cambio vive en el adaptador.

### Nit

2. `src-tauri/src/terminal/image_fetch.rs:178`: un error en el último frame descarta toda la animación.
   - Defecto: `frame.ok()?` devuelve `None` ante cualquier error, aunque ya haya varios frames decodificados.
   - El `gif` 0.13.3 devuelve `UnexpectedEof` si falta el trailer `0x3B` (`gif-0.13.3/src/reader/mod.rs:213`).
   - Escenario: un GIF de 60 frames sin trailer o con el final truncado. Los navegadores lo animan; Nergal muestra solo el primer frame.
   - El spec pide justo este fallback, así que no es un bug de implementación. Fix opcional: con 2 o más frames completos, servir kind 2 con esos frames y ajustar el spec.

3. `src-tauri/src/terminal/image_fetch.rs:180`: el veredicto de fallback no se recuerda, y cada refetch repite el decode.
   - Defecto: cada hide libera los bitmaps, y cada show vuelve a llamar `terminal_image`. El backend decodifica todo otra vez.
   - Escenario: un screen recording de 1920x1080 con 40 frames. Cada cambio de sesión decodifica unos 12 frames (100 MB) y los descarta para servir kind 1.
   - Un GIF kind 2 de 480x270 con 100 frames manda 52 MB por IPC en cada vuelta a la sesión.
   - El costo está acotado por los slots y los límites. Fix: guardar por hash, en la sesión, que el GIF cae en kind 1, y saltar el decode en los refetch.

Veredicto: aprobable tras corregir el hallazgo 1; los nits pueden quedar como follow-up.
