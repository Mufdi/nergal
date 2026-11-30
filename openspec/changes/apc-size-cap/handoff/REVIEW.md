## Adversarial review

Alcance: `git diff main...HEAD`, con foco en `apc_guard.rs`, su wiring en `advance_bytes` y los tests.
Referencia: `vtparse` 0.6.2 en el tag `20240203-110809-5046fc22` (`transitions.rs`, `lib.rs`).

### Verificado sin hallazgos

- La tabla del guard coincide con `vtparse`. `escape` (`transitions.rs:68-91`) mantiene el estado en C0 sin CAN/SUB, `0x7f`, ESC y `0xa0-0xff`.
- `apc_string` (`transitions.rs:281-290`) guarda `0x00-0x17`, `0x19`, `0x1c-0x7f`. `is_kept` (`apc_guard.rs:23-25`) usa el mismo rango.
- `0x9f` lleva a `SosPmString`, no a APC (`transitions.rs:41`). Ningún C1 de 8 bits ni C1 codificado en UTF-8 abre un APC.
- El parser solo entra a `ApcString` desde `Escape` con `_`. El guard pasa a `Esc` con todo ESC, también en `Dropping`.
- El único desvío es el caso seguro ya documentado: un ESC tragado dentro de una secuencia UTF-8 inválida (`lib.rs:615-664`).
- Fuzz diferencial en un crate temporal fuera del repo: 400 000 streams aleatorios, cap 8, cortes de lectura aleatorios.
- El alfabeto incluyó ESC, `_`, `]`, `P`, `X`, `^`, `[`, CAN, SUB, BEL, `0x7f`, `0x80`, `0x90`, `0x9b`, `0x9c`, `0x9d`, `0x9f`, `0xa5`, `0xff`.
- Sin bytes UTF-8 de arranque: cero payloads sobre el cap y cero entradas inofensivas alteradas.
- Sin bytes UTF-8 de arranque: eventos no-APC idénticos entre raw y guarded, aun con 2221 cortes (CAN excluido).
- Con bytes UTF-8 de arranque: el límite del payload se cumple siempre. Las 39 alteraciones vienen todas del ESC tragado.
- El resultado no depende de dónde se corta la lectura.
- Un solo punto de entrada (`pty.rs:915` hacia `advance_bytes`). Ningún código recrea el parser o el guard en producción.
- Los dos parsers reciben el mismo slice (`session.rs:363-364`). El scanner de OSC 7501 y `track_sync_mode` siguen con bytes raw. El guard nunca descarta un ESC, así que no divergen.
- Sin panics: `bytes[..i]` usa `i < len`, y `kept + 1` nunca pasa el cap.
- Kitty: 4096² RGBA son 64 MiB, unos 85,4 MiB en base64. Eso queda bajo 96 MiB. `max_side` no es configurable en producción.
- Respuestas al PTY: un corte solo genera la respuesta que el propio programa pidió. Los tests 2.3a y 2.3b usan DA1 como centinela de orden.
- `Dropping` sin terminador oculta la salida igual que hoy: `vtparse` sin guard también queda en `ApcString`. La diferencia es que la memoria queda acotada.
- `cargo test apc_guard`: 19 passed.

### Hallazgos

1. **nit** · `src-tauri/src/terminal/apc_guard.rs:41-84`
   - Defecto: el guard recorre cada byte con el `match` completo, también en `Ground`, que es el caso común.
   - Escenario: un benchmark release sobre 64 MiB de salida mixta. El guard tarda ~100-130 ms. Un salto al siguiente ESC tarda ~25-40 ms.
   - Hoy es ~3-4 % del pipeline (~3,4 s), dentro del margen de 10 %. Aun así es el costo dominante del guard.
   - Fix: en `Ground` con `out` en `None`, saltar con `iter().position(|&b| b == ESC)` o `memchr`. Después, retomar la máquina byte a byte.

2. **nit** · `openspec/changes/apc-size-cap/handoff/evidence.md:9`, `src-tauri/src/terminal/session_placeholder_tests.rs:661`
   - Defecto: la evidencia 4.5 no sostiene el margen de 10 %. Es una sola corrida, y el ruido supera ese margen.
   - Escenario: la corrida sin key reader (4,113 s) salió más lenta que la corrida con key reader (3,382 s). Ese ruido de ~20 % hace que 1,054x no sea concluyente.
   - Fix: registrar tres corridas por configuración y alternar el orden. Con el fast path del hallazgo 1, el margen queda holgado.

3. **nit** · `src-tauri/src/terminal/apc_guard_tests.rs:278-310`
   - Defecto: el oráculo solo prueba entradas que empiezan en `ESC` desde un parser en `Ground`. No entra por OSC, DCS, SOS/PM, CSI ni C1.
   - Defecto: tampoco compara los eventos no-APC después de un corte, ni corta las lecturas al azar.
   - Escenario: un bump de wezterm cambia la tabla de otro estado y deja un camino nuevo hacia `ApcString`. Los tests actuales no lo detectan.
   - El diseño cuenta con estos tests para detectar ese drift.
   - Fix: agregar un test diferencial con streams aleatorios de semilla fija y cortes aleatorios. Debe usar el alfabeto de arriba, sin bytes `0xc2-0xf4`.
   - El test debe exigir payload ≤ cap, salida igual a la entrada si el raw no supera el cap, y eventos no-APC iguales sin contar CAN.

### Veredicto

Aprobado: no hay defectos importantes; los tres nits son opcionales y ninguno bloquea el walk.
