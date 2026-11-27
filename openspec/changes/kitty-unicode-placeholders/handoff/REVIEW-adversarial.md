# Revisión adversarial: kitty-unicode-placeholders (FRI-624)

Rama `mufdidev/fri-624-kitty-placeholders`, diff `main..HEAD -- src-tauri docs`. Fecha: 2026-11-26.

## Alcance y método

- Se leyó todo el código nuevo: `kitty_apc.rs`, `kitty_placeholder.rs`, `kitty_virtual.rs`, `kitty_gate.rs` y el diff de `session.rs`.
- Se contrastó con wezterm/termwiz en el tag fijado: `Parser::parse`, `parse_apc`, `ThreadedWriter`, `perform_actions`, `ImageDataType::dimensions` y `compute_hash`.
- Se ejecutaron `cargo clippy --lib -- -D warnings` (limpio) y `cargo test --lib -- kitty placeholder`: 159 pasan, 1 falla por tiempo (hallazgo 1).
- Se siguieron los flujos reales: el probe de Claude Code con DA1, la transmisión por chunks con `m=1,q=2`, las filas `38;5;N` y `38;2;R;G;B`, `d=I`, yazi (`C=1`, sin `c`/`r`, `d=A`), chafa directo, sixel e iTerm2.

## Verificado sin hallazgos

- **Alineación del key reader.** Hay un único punto de entrada (`session.rs:316-317`). Los dos parsers reciben los mismos bytes en la misma llamada. termwiz solo se salta vtparse en el modo tmux control (`WZ/termwiz/src/escape/parser/mod.rs:86-115`). Allí `pair` da claves por defecto y nunca permite una respuesta (`kitty_apc.rs:103-127`). Un UTF-8 partido entre lecturas queda en el estado de vtparse en ambos parsers.
- **Fast path (`session.rs:318-327`).** Para acciones que no son kitty, `run` solo cambia `swallow_terminator` (`kitty_gate.rs:300-303`). El fast path exige que ese flag esté en false. Un transfer en curso no cambia con acciones normales. Sixel e iTerm2 no tienen footprint (`session.rs:35-48`). El `ESC \` que llega en la lectura siguiente toma el camino lento y se traga bien.
- **Orden de respuestas.** `apply_items` ejecuta el lote previo y luego escribe la respuesta en la cola directamente (`session.rs:374-383`). wezterm responde a las secuencias posteriores, DA1 incluido, después, por su `ThreadedWriter`. Una respuesta de wezterm a una secuencia anterior puede llegar después; el diseño lo acepta (D6).
- **Respuestas no deseadas.** Solo `judge_query` crea un `Reply` (`kitty_gate.rs:401-413`). Exige un par igual, `q` ausente o `0`, sin `m=1`, datos directos y la longitud exacta. La respuesta solo lleva el id decimal. `t=f`, `t=t` y `t=s` fallan en `check_transmit` antes de cualquier acceso a archivos.
- **Ledger y store.** El gate es el único productor de operaciones. Los `Store` que emite siempre pasan `build` (`kitty_virtual.rs:102-134`): la longitud, el formato y el `IHDR` ya están validados. `Place` y `Remove` solo salen para ids del ledger. Un reemplazo devuelve el cargo anterior antes de comprobar el nuevo (`kitty_gate.rs:144-165`). No hay deriva entre los dos.
- **Reglas de delete.** `d=a`/`d=A` llegan al emulador solo con `emulator_touched`, y `d=i`/`d=I` solo con `totals.transmissions > 0` (`kitty_gate.rs:437-441`). El ledger y el store se actualizan antes del límite de deletes. Coincide con D7.
- **Resolución de placeholders.** Las tres reglas de inferencia coinciden con kitty (`kitty_placeholder.rs:380-400`). El id de true color se recupera exacto con `round` (`:402-412`). La fusión de runs compara floats, pero los productos de enteros por debajo de 2^24 son exactos en f32 (`:493-503`). El scrollback usa `lines_in_phys_range` (`session.rs:704`). El frontend ordena por `z` en cada capa (`imageLayers.ts:21-28`).
- **Fetch.** Un PNG virtual se guarda como `EncodedFile` y sale como kind 1 por `payload_for` (`image_fetch.rs:126-130`). `dimensions()` solo lee la cabecera. El registry tiene entradas `Weak`, así que un delete deja de servir la imagen.
- **Memoria y CPU.** El store está acotado a 256 MiB y 1024 entradas. Hay un transfer en curso de 64 MiB como máximo. Cada lectura vacía los payloads del key reader. La resolución cuesta O(1) por celda. Los logs de desalineación solo salen en el camino lento, y el modo tmux no produce acciones kitty, así que no inunda el log.
- **Panics.** No se encontró ningún camino de panic: los índices están acotados, la aritmética satura o está comprobada, y la aserción de `new_single_frame` está garantizada.

## Hallazgos

### 1. [Nit] Un test FRI-613 con límite de tiempo en debug falla según la carga

- **Ubicación:** `src-tauri/src/terminal/session_kitty_tests.rs:746-790` (`held_image_cells_never_exceed_the_forwarded_placed_cells_under_random_traffic`).
- **Escenario:** el test exige menos de 2 s en perfil debug. Ahora `advance_bytes` también ejecuta el key reader y el emparejamiento. En este host (load average 20) falló 2 de 5 veces: 2,05 s y 2,83 s. Una ejecución tranquila tardó 0,89 s. Un runner de CI lento puede fallar de forma intermitente.
- **Corrección sugerida:** marcar el test `#[ignore]` y medirlo en release, como los otros tests con tiempo. Otra opción es separar la aserción de tiempo del invariante. No es un bug de producto.

### 2. [Nit] El árbol de `docs/architecture.md` no lista los módulos kitty

- **Ubicación:** `docs/architecture.md:59`.
- **Escenario:** la línea lista `session, emitter, differ, input, transcript_parser, program_status, write_queue`. Faltan `kitty_gate` e `image_fetch` (de FRI-613) y los nuevos `kitty_apc`, `kitty_placeholder` y `kitty_virtual`. El párrafo de la línea 67 sí los describe.
- **Corrección sugerida:** agregar los cinco módulos a la línea 59.

### 3. [Nit] El doc comment de `advance_bytes` ya no describe bien las queries

- **Ubicación:** `src-tauri/src/terminal/session.rs:296-298`.
- **Escenario:** el comentario dice "queries are answered here, before the chunk is parsed". Es cierto para OSC 7501. La query kitty se responde después del parse, en `apply_items`. Un lector puede creer que la respuesta kitty también sale antes del parse.
- **Corrección sugerida:** escribir "OSC 7501 queries are answered here…" y agregar que la respuesta kitty sale en orden desde `apply_items`.

### 4. [Nit] Comentario WHAT sobre una tupla anónima de 5 campos

- **Ubicación:** `src-tauri/src/terminal/kitty_placeholder.rs:505-509`.
- **Escenario:** el doc comment solo explica el orden de `(Arc<ImageData>, u32, u32, u32, u32)`. Es un comentario WHAT que la regla del proyecto prohíbe. Además, es fácil cambiar `width` por `columns` en el lado de la sesión (`session.rs:763-771`) sin que el compilador lo detecte.
- **Corrección sugerida:** pasar una referencia a `VirtualImage` o una struct con nombre, y borrar el comentario.

### 5. [Nit] Los tests de delete de FRI-613 ya no ejercitan la regla de producción

- **Ubicación:** `src-tauri/src/terminal/kitty_gate.rs:248-268` (`admit` con `DeleteRule::Always`).
- **Escenario:** producción solo llama a `admit_keyed` (`session.rs:328-330`). `admit` y `DeleteRule::Always` ahora solo los usan los tests. Los tests bloqueados de FRI-613 sobre deletes prueban una regla que la app nunca aplica. La desviación está registrada en `handoff/evidence.md`. Hoy solo `kitty_gate_keyed_tests.rs` cubre la regla real.
- **Corrección sugerida:** ninguna obligatoria. Al archivar, anotar en el spec o en el doc comment de `admit` que es solo una superficie de compatibilidad para tests.

## Fuera del código

- Las tareas 5.3 a 5.9 (recorridos manuales: Claude Code `kittyGraphics=yes`, imágenes de mods RGBA y PNG, yazi en la sesión y en el quake terminal, chafa, los probes de archivo, `NERGAL_DISABLE_KITTY` y `NERGAL_KITTY_QUERY`) siguen abiertas. El change no se puede archivar hasta completarlas.

## Resumen

- Critical: 0
- Important: 0
- Nit: 5

VERDICT: PASS
