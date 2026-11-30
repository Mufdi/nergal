# Revisión de seguridad: kitty-unicode-placeholders (FRI-624)

Rama `mufdidev/fri-624-kitty-placeholders`, diff `main..HEAD -- src-tauri`. Fecha: 2026-11-26. Nivel de riesgo: CRITICAL.

## Modelo de amenaza y alcance

- El atacante controla el flujo de bytes del PTY: un programa en la terminal, un archivo mostrado con `cat` o la salida remota por ssh.
- Se leyó el código nuevo completo: `kitty_apc.rs`, `kitty_placeholder.rs`, `kitty_virtual.rs`, `kitty_gate.rs` y el diff de `session.rs`.
- Se contrastó con wezterm en `5046fc2`: `vtparse/src/lib.rs`, `termwiz/src/escape/parser/mod.rs`, `termwiz/src/escape/apc.rs::parse_apc` y `termwiz/src/image.rs`.
- También se revisaron `image_fetch.rs`, `write_queue.rs`, `pty.rs:148-166` y el decode del frontend (`terminalService.ts:454-460`).
- Se ejecutó `cargo test --lib -- kitty placeholder`: 160 pasan, 0 fallan, 4 ignorados.
- No se repiten los hallazgos de `REVIEW-adversarial.md`.
- Según el pedido del usuario, solo cuentan: acceso a archivos, escrituras no deseadas al PTY, crashes o aborts, y crecimiento de memoria o CPU por encima del peor caso escrito.

## Verificado sin hallazgos

### Escrituras al PTY

- La única escritura nueva es `GateItem::Reply` (`session.rs:374-383`). Solo `judge_query` la crea (`kitty_gate.rs:392-396`, `:401-413`).
- La respuesta es `format!("\x1b_Gi={image_id};OK\x1b\\")` con `image_id: u32` (`kitty_gate.rs:412`). Lleva como máximo 10 dígitos decimales. No refleja ningún byte del atacante fuera de esos dígitos.
- Un `i` mayor que `u32::MAX` o no numérico falla en `geti` de termwiz. Entonces `image_id` es `None` y no hay respuesta (`kitty_gate.rs:405`).
- La respuesta exige claves emparejadas por igualdad (`kitty_apc.rs:108-115`), `q` ausente o `0` (`kitty_apc.rs:96`, mismo criterio que `KittyImageVerbosity::from_keys`, `apc.rs:447-453`), sin `m=1`, datos directos y longitud exacta.
- Si las claves no se emparejan, `KittyKeys::default()` da `reply_allowed = false` (`kitty_apc.rs:8-12`). El modo tmux control no produce respuestas.
- Ningún item de emulador puede responder: todo kitty que llega a wezterm sale con `KittyImageVerbosity::Quiet` (`kitty_gate.rs:368`, `:465`, `:677`). La query nunca llega a wezterm.
- `NERGAL_DISABLE_KITTY=1` corta antes de `judge` (`kitty_gate.rs:317-319`). `NERGAL_KITTY_QUERY=0` corta en `judge_query` (`:402`).

### Amplificación

- La query válida más corta tiene unos 30 bytes (`ESC _ G a=q,i=1,s=1,v=1,f=24;AAAA ESC \`). La respuesta tiene entre 11 y 20 bytes. La razón es menor que 1.
- Cada query decodifica a lo sumo `expected_len` bytes, que el atacante tiene que enviar en base64 (`kitty_gate.rs:408`, `:912-918`). El costo de CPU es lineal en la entrada.
- La cola `PtyWriteQueue` sin tope es previa y ya está en Risks (`design.md:161`). El DA1 amplifica más que esta respuesta.

### Archivos, temp y shm

- `check_transmit` y `check_virtual_transmit` exigen `Direct` o `DirectBin` (`kitty_gate.rs:692-699`, `:728-737`). `t=f`, `t=t` y `t=s` se descartan antes de leer ningún path.
- El store virtual construye `ImageData` en memoria (`kitty_virtual.rs:125`, `:130`). Nunca llama `swap_out`. Nergal tampoco inicializa `BlobManager` (no hay referencias en `src-tauri/src`).
- `payload_for` sirve un PNG virtual como kind 1 desde memoria (`image_fetch.rs:126-131`). `dimensions()` solo lee la cabecera (`termwiz/src/image.rs:344-359`).

### Panics alcanzables desde el PTY

- Tabla de diacríticos: `binary_search` sobre una tabla ordenada, con `get_mut` acotado a 3 slots (`kitty_placeholder.rs:347-356`). Un índice mayor que 255 para `msb` da `Malformed`, no un panic (`:364`).
- Color: `channel` usa `clamp(0.0, 255.0)` con límites constantes (`:403`). `msb << 24` opera sobre un `u32` que viene de un `u8` (`:532`).
- Geometría: `Geometry::new` rechaza los ceros (`:434`). `frac` y `pad` hacen `clamp` con límites constantes, así que un NaN no causa panic (`:475-476`). `cell_pixels` divide por `cols.max(1)` y `rows.max(1)` (`session.rs` `cell_pixels`). `implied_footprint` usa `max(1)` (`kitty_gate.rs:890-891`).
- PNG `IHDR`: todo acceso usa `get(..)?` (`kitty_gate.rs:898-908`, `kitty_virtual.rs:136-140`).
- base64: `decode_chunk` devuelve `Option` (`kitty_gate.rs:912-918`).
- Ensamblado de chunks: `remaining` satura (`:115-121`). `items[before..]` cumple `before <= len` (`:288-292`).
- Ledger: `live_bytes - held` no hace underflow, porque `live_bytes` siempre es la suma de `charged` (`:144-180`).
- `new_single_frame` calcula `width * height * 4` en `u32` y hace `assert_eq!` (`termwiz/src/image.rs:269-278`). El gate limita cada lado a 4096, así que el producto vale como máximo 2^26. `build` verifica la longitud antes (`kitty_virtual.rs:108-120`).
- El segundo `VTParser` y el segundo `parse_apc` reciben los mismos bytes que termwiz. Fuera del modo tmux no agregan superficie de panic. Dentro del modo tmux, vtparse es el mismo autómata que termwiz usa fuera de él.

### Memoria y CPU

- Store virtual: 256 MiB vivos y 1024 entradas (`kitty_gate.rs:55-56`, `:144-165`). La carga es `max(w*h*4, bytes guardados, 4 KiB)` (`:648-650`). Cubre el RGBA guardado y el tamaño que WebKit decodifica.
- Un transfer en curso como máximo: 64 MiB raw (4096 x 4096 x 4) o 64 MiB PNG (`MAX_PNG_BYTES`, `:30`, `:118`). `decode_chunk` rechaza un chunk demasiado largo antes de alocar (`:913`). El pico transitorio (RGB + RGBA + imagen reemplazada) coincide con "y su copia decodificada" (`design.md:90`).
- `trip()` no cancela un transfer virtual (`:791-799`), pero sigue habiendo un único `Option<Transfer>`.
- `feed` vacía `payloads` en cada llamada (`kitty_apc.rs:62-70`). `pair` consume todos los records (`:103-127`). El fast path los descarta (`session.rs:321-329`). Nada se acumula entre lecturas.
- Resolución por snapshot: `parse_cell` corta en el cuarto carácter (`kitty_placeholder.rs:348-351`). `resolve_line` hace O(1) por celda: un lookup en el `HashMap`, un clon de `Arc` y aritmética (`:515-553`). Las runs por línea son como máximo `cols`. El registro y `hash_to_hex` corren una vez por imagen distinta y por frame (`session.rs:779-786`), como máximo `min(celdas, 1024)`. El hash se calcula al crear la imagen, no por frame (`termwiz/src/image.rs:545-569`).
- Una pantalla llena de placeholders que alternan imágenes produce una run por celda. Eso cuesta O(celdas visibles) por frame, el mismo orden que los `CellSnapshot`. No pasa el peor caso escrito.

### PNG sin decodificar hacia WebKit

- El gate exige la firma, un primer chunk `IHDR` de longitud 13 y cada lado en 1..=4096 (`kitty_gate.rs:898-908`).
- `payload_for` toma el tamaño de la cabecera con el crate `image`. Ese crate lee el mismo `IHDR` (`termwiz/src/image.rs:345-350`).
- El frontend usa `createImageBitmap` sobre el blob (`terminalService.ts:459`). WebKit decodifica el primer frame con el tamaño del `IHDR`, a 4 bytes por píxel. Eso coincide con la carga `w*h*4` del ledger.
- Un `IHDR` que miente sobre el tamaño solo puede fallar en WebKit. No hace crecer la memoria del backend por encima de la carga (`design.md:152`).

## Hallazgos

### 1. [Nit] El key reader también duplica el buffer OSC sin tope, y FRI-629 solo cubre APC

- **Ubicación:** `src-tauri/src/terminal/kitty_apc.rs:41-61` (segundo `VTParser`), `session.rs:316`. Upstream: `vtparse/src/lib.rs:300-329` (`OscState::put`).
- **Escenario:** un `cat` de `ESC ] 0 ;` seguido de varios GB sin terminador. vtparse agrega cada byte a `osc.buffer`. Solo deja de crecer después de 64 separadores `;` (`full`). El collector ignora `osc_dispatch`, pero vtparse guarda los bytes antes de despachar. Ahora los dos parsers guardan el mismo OSC, así que la memoria crece el doble de rápido. Lo mismo vale para el APC sin terminar, que el design ya acepta (`design.md:148`).
- **Por qué importa:** el crecimiento sin tope es previo, así que el cambio no crea una clase nueva. Pero la nota de Risks y FRI-629 solo nombran el APC. FRI-629 ("El buffer de un APC no tiene tope", estado Todo) no menciona OSC. Un fix futuro limitado a APC dejaría sin tope el OSC en ambos parsers.
- **Corrección:** no hace falta cambiar código en FRI-624. Ampliar FRI-629 a OSC y APC. Registrar en FRI-629 que el corte debe ocurrir sobre los bytes, antes de `kitty_keys.feed` y de `parser.parse_as_vec` (`session.rs:316-317`). Así un solo corte cubre los dos parsers. Cambiar la línea `design.md:148` a "Double APC and OSC buffering".

### 2. [Nit] La respuesta `OK` llega al line editor del shell cuando un `cat` o ssh dispara la query

- **Ubicación:** `src-tauri/src/terminal/kitty_gate.rs:412`, `session.rs:374-383`.
- **Escenario:** un archivo con una query válida, mostrado con `cat`. Nergal escribe `ESC _ G i=N ; OK ESC \` en el PTY. `cat` no lee stdin, así que los bytes llegan al shell cuando vuelve al prompt. En bash (modo emacs), `ESC _` es `yank-last-arg` y `ESC \` es `delete-horizontal-space`. El texto `Gi=N;OK` queda en la línea. No hay CR ni LF, así que no se ejecuta nada. El atacante solo controla los dígitos de `N`.
- **Por qué importa:** es una escritura al PTY que el usuario no pidió. Es la misma clase que DA1 y que el propio kitty, y no permite ejecución. `design.md:73` dice que la respuesta "no puede inyectar secuencias". Es cierto, pero no menciona este efecto visible en el prompt.
- **Corrección:** no hace falta cambiar código. Agregar una línea en Risks: "un archivo mostrado con `cat` puede dejar `Gi=N;OK` en la línea del shell, sin salto de línea; igual que DA1; `NERGAL_KITTY_QUERY=0` lo apaga".

## Resumen

- Critical: 0
- Important: 0
- Nit: 2

Postura general: buena. La única escritura nueva al PTY es la respuesta `OK` a una query directa bien emparejada. Solo lleva el id decimal `u32` y no amplifica. No hay camino a archivos, temp o shm. No se encontró ningún panic alcanzable desde el PTY. El store virtual, el transfer en curso y la resolución por snapshot respetan los límites escritos en D7 y D9. Los dos hallazgos son de documentación y de alcance de FRI-629.

Prioridades:

1. Ampliar FRI-629 a OSC y fijar el corte antes de los dos parsers (hallazgo 1).
2. Agregar a Risks el efecto de la respuesta en el prompt del shell (hallazgo 2).
3. Ninguna tercera acción bloqueante.

VERDICT: PASS
