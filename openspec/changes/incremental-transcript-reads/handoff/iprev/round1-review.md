Hay dos defectos high, así que el plan necesita revisión antes de implementarse.

## Hallazgos

1. **High — La regla de "complete lines only" rompe un test existente y la equivalencia con un full read** (`design.md` D3, `cost.rs:260-264`, `cost.rs:306`).
   - `write_transcript` une las líneas con `"\n"` y no deja newline final.
   - `scan_transcript_cost_equals_parse_cost_from_transcript` espera 107 tokens y effort `low`.
   - Con D3 la última línea queda sin leer: daría 100 tokens y effort `high`. La task 1.6 fallaría.
   - En producción, un transcript que termina sin newline nunca contaría su último record, y el full read de hoy sí lo cuenta.
   - Fix sugerido: parsear el segmento final sin newline y consumirlo si es un JSON object válido. Un objeto truncado nunca es JSON válido, así que no hay doble conteo. Cuando llegue el `\n`, será una línea vacía que se ignora. Ajustar el scenario "Partial last line" del spec.

2. **High — Las líneas de más de 1 MiB no están contempladas en el loop de bloques** (`design.md` D5, `implementation.md` § Cost scan).
   - Los `tool_result` y las imágenes base64 superan 1 MiB por línea en transcripts reales.
   - Si un bloque no tiene newline, "cortar en el último newline" no avanza nada. El scan se estanca o pierde datos.
   - El plan debe arrastrar el resto entre bloques y aceptar que el buffer crezca hasta el largo de la línea.
   - La cota de memoria real es 1 MiB más la línea más larga, y debe quedar escrita así.
   - La task 1.5 debe incluir una sola línea de más de 1 MiB con usage.

3. **Medium — Un único lock global serializa I/O de archivos distintos dentro de tasks de tokio** (D1, `hooks/server.rs:370`).
   - El hook se procesa de forma síncrona dentro de `tokio::spawn`.
   - Tras un restart, los primeros scans de varios archivos de 900 MB se encolan uno detrás de otro.
   - Cada Stop en espera bloquea un worker de tokio, y eso puede retrasar otros hooks, incluido el plan-review.
   - Fix sugerido: un `Arc<Mutex<ScanState>>` por path. El lock del map se usa solo para lookup e insert, y el I/O corre bajo el lock de esa entrada.

4. **Medium — No se define qué pasa con un error de I/O a mitad del scan** (`implementation.md` § Cost scan).
   - Si se avanza el offset sin sumar, o se suma sin avanzarlo, los totales derivan de forma permanente.
   - El plan debe hacer commit de offset y sumas juntos, por bloque procesado, y descartar el resto ante un error.
   - Falta un test que lo cubra.

5. **Low — Cambia el manejo de UTF-8 inválido en el cost scan** (D3, `cost.rs:93-94`).
   - Hoy `lines()` descarta toda línea con UTF-8 inválido.
   - Si el nuevo path convierte de forma lossy, esa línea parsearía y sumaría tokens.
   - El plan debe exigir `from_utf8` estricto y saltar la línea, para mantener los totales iguales.

6. **Low — El spec de `read_tail` promete "same text" en casos donde el código actual hace panic o falla** (`mcp/summary/mod.rs:188-197`).
   - `raw[start..]` hace panic si `start` no cae en un char boundary.
   - `read_to_string` falla si el archivo tiene UTF-8 inválido.
   - El spec debe limitar la equivalencia a UTF-8 válido con cortes ASCII.
   - El test de propiedad (task 2.1) debe usar una referencia que no haga panic.

7. **Low — `read_to_end` puede leer más que el budget si la sesión sigue escribiendo** (D6).
   - Entre leer `len` y leer el archivo pueden agregarse bytes. El resultado excedería el budget y podría terminar en media línea.
   - Fix sugerido: `take(budget)` sobre el reader, fijado al `len` leído.

8. **Low — Dos tests no son observables tal como están escritos** (tasks 1.1 y 1.5, spec "skip JSON parsing" y "read only the appended bytes").
   - El conteo de parseos y los bytes leídos no se exponen hoy.
   - Sugerencia: extraer `fn needs_parse(&[u8]) -> bool` y exponer en tests el offset del cache, o los bytes leídos.

9. **Low — La task manual 3.5 no se puede ejecutar como está escrita** (`commands/tasks_costs.rs:53`).
   - `get_cost` no tiene ningún caller en `src/`, así que no se puede comparar contra él desde la UI.
   - Sugerencia: comparar el costo del status bar con un full read en un test o desde el CLI.
   - De paso, el escenario de "concurrent callers" en la práctica es solo Stop contra Stop.

Rollback (revertir el código, sin migración) y el gating `cfg(unix)`/`cfg(not(unix))` del inode están bien planteados.

VERDICT: REVISE
