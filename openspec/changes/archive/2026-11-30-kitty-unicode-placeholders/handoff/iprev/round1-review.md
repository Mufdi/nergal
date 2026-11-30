Revisé el plan contra el código de Nergal y contra wezterm `5046fc2`. Estas afirmaciones del plan son correctas:

- **Mismo parser:** termwiz pasa todo por `vtparse` y solo emite la acción kitty si `parse_apc` acepta el APC (`termwiz/src/escape/parser/mod.rs:216-222`). Si el lector recibe los mismos bytes, queda alineado. Fuera del modo control de tmux, solo `advance_bytes` alimenta el parser (`session.rs:300`).
- **Orden de respuestas:** `QueueWriter` envía al canal en el momento del `write`. wezterm escribe sus respuestas a través de `BufWriter` y un hilo (`terminalstate/mod.rs:448-509`). Por eso el OK que se escribe antes del lote siguiente llega antes que el DA1.
- **Celdas placeholder:** U+10EEEE ocupa 1 columna y los diacríticos 0, porque el ancho se suma por carácter (`cell.rs:965-1005`). Un grafema de ancho 0 al inicio de un flush se descarta (`performer.rs:132-143`). La inferencia recupera la celda cortada entre lecturas, salvo la columna 0.
- **Identidad hacia yazi:** XTVERSION responde `nergal` (`session.rs:194-198`). `TERM` es `xterm-256color` y no hay `TERM_PROGRAM`, así que yazi no se identifica como WezTerm.
- **Columnas en 0:** no es alcanzable, porque `pty.rs:236` lo filtra.

## Hallazgos

1. **medium — Responder OK cambia el comportamiento de cualquier programa que sondea kitty.**
   - La sonda estándar (`t=d,f=24`) ahora recibe OK.
   - Un programa que elige kitty por esa respuesta y luego usa algo que el gate descarta ya no dibuja nada. Antes caía a sixel o iTerm2, que Nergal soporta. Lo que el gate descarta: PNG directo `f=100`, `o=z`, `t=t`/`t=f`/`t=s`, colocaciones sin `c`/`r`, `a=f`.
   - Ejemplo probable: timg, que transmite PNG por kitty. No lo verifiqué; timg y viu no están instalados aquí.
   - Los Risks de design.md solo mencionan "A PNG query stays unanswered".
   - Corrección: registrar esta regresión como aceptada en Risks y en el proposal (Impact). Además, poner un interruptor solo para la respuesta (p. ej. `NERGAL_KITTY_QUERY=0`). Hoy el rollback es `NERGAL_DISABLE_KITTY=1`, que también apaga chafa, o un cambio de código.
   - Opcional y barato: aceptar colocaciones directas sin `c`/`r` calculando `ceil(w/cw)` acotado al terminal, igual que en las virtuales.

2. **medium — Si el emparejamiento falla, se puede escribir una respuesta no pedida.**
   - Spec "Nergal reads kitty keys…" y D2: tras una falla, la acción se trata "as having no `q` key".
   - Sin `q`, `quiet=false`. Una consulta que traía `q=1`/`q=2` recibiría un OK no pedido.
   - Esto contradice la propia garantía de D2 ("a divergence can cost a picture but never safety").
   - La divergencia es real en el modo control de tmux: en error de parseo termwiz re-alimenta `err_buf.to_string()`, no los bytes originales (`parser/mod.rs:86-115`).
   - Corrección: una acción sin registro válido nunca produce `Reply` (tratarla como quiet). Agregar ese test en 1.1/3.1.

3. **low — Falta un test de PNG truncado.**
   - `png_size` lee el ancho en el offset 16 y el alto en el 20.
   - Los tests de 3.1 no incluyen un archivo de solo firma, firma más un IHDR parcial, ni 23 bytes.
   - Un slice directo entraría en pánico con bytes del PTY. Corrección: exigir `get(..)` y esos tres casos.

4. **low — El tope de deletes puede pausar un terminal donde todavía dibuja yazi.**
   - Con una sola transmisión previa hacia el emulador (p. ej. un `chafa` en el mismo quake), cada `d=A` de yazi cuenta hacia el tope de 4096 deletes.
   - Al llegar, `trip()` muestra el aviso de pausa aunque yazi sigue dibujando. También anula un `transfer` virtual en curso (`kitty_gate.rs:376`).
   - Corrección: reenviar `All` solo si hubo alguna transmisión o colocación al emulador desde el último `All` reenviado. Y no anular una transferencia virtual en `trip()`.

5. **low — Tests pesados en debug.**
   - 3.1 pide 100 × 64 MiB y 5 × 64 MiB con los límites por defecto.
   - 4.1 pide 500 × 1,9 MiB: decodificación base64 más dos SHA-256 por imagen (`new_single_frame` y `with_data`).
   - Esto puede tardar minutos en `cargo test`. Corrección: `GateLimits` inyectados y pequeños, y dejar un solo caso con los valores por defecto en `--release --ignored`.

6. **low — Dos imágenes virtuales con los mismos píxeles comparten hash.**
   - El hash de `Rgba8` no incluye las dimensiones (`image.rs:269-310`).
   - Dos imágenes virtuales con los mismos bytes y distinto tamaño (p. ej. color sólido 20x40 y 40x20) chocan en `ImageRegistry`. `terminal_image` sirve entonces el tamaño equivocado.
   - Es poco probable con Claude Code o yazi. Basta con anotarlo.

7. **low (preexistente) — La cola de escritura no tiene límite.**
   - `PtyWriteQueue` es un mpsc sin cota (`write_queue.rs:14`). DA1 ya amplifica unas 8×.
   - La respuesta kitty es menor que la consulta, así que no agrava el caso. Basta una línea en Risks.

VERDICT: REVISE
