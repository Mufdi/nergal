Revisé los 7 hallazgos de la ronda 1 contra el diff y contra el código (`kitty_gate.rs`, `session.rs`, `termwiz/src/escape/parser/mod.rs`, `apc.rs`). Los 7 están resueltos:

- **1 (sondeo y regresión):** la regresión queda aceptada en Risks y en Impact. `NERGAL_KITTY_QUERY=0` apaga solo la respuesta. Se lee igual que `DISABLE_ENV` (`kitty_gate.rs:94-97`) y tiene escenario, test 3.1/4.1 y walk 5.9.
- **2 (respuesta sin emparejar):** `reply_allowed` es `false` por defecto, también al fallar el emparejamiento o al faltar registro. Verifiqué que `parse_apc` valida `q` también para `a=q` (`apc.rs:1079`, `from_keys` rechaza valores distintos de vacío, 0, 1 y 2). Para responder hace falta un registro igual, tomado de los bytes crudos, sin `q` o con `q=0`. Eso solo ocurre si el programa envió esa consulta. El riesgo queda cerrado por construcción.
- **3 (PNG truncado):** `get(..)` más los tres casos truncados, en el escenario y en 3.1.
- **4 (tope de deletes y `trip()`):** la regla `emulator_touched` y el `trip()` que conserva la transferencia virtual son coherentes con el código. La continuación se evalúa antes de `capped` (`kitty_gate.rs:148-152`). La transferencia virtual sobrevive al `mark_capped()` que llega desde `apply_items` después de `admit_keyed`. El escenario "A cap reached mid-transfer…" ejercita justo ese orden.
- **5, 6 y 7:** los límites inyectados (vía `set_kitty_limits`, `session.rs:221`), el caso por defecto `#[ignore]` en release y las dos líneas de Risks están aplicados.

No encontré crashes, acceso a archivos, respuestas no pedidas ni crecimiento sin cota nuevos.

## Hallazgos

1. **low — En modo control de tmux, los dos `vtparse` divergen más allá de una lectura.**
   - En modo tmux, termwiz no le pasa bytes a su `VTParser` (`parser/mod.rs:86-115`). Ese parser queda en el estado DCS de `ESC P 1000 p` mientras el lector sigue con los bytes crudos.
   - D2 dice "Both parsers run the same state machine on the same bytes". Eso deja de ser cierto desde ahí, hasta el siguiente `ESC` que los vuelve a juntar.
   - El chequeo de igualdad y `reply_allowed` lo cubren. El costo es, como mucho, una imagen de Claude Code dibujada en el cursor tras salir del modo tmux.
   - Corrección: una frase en D2 o en Risks. No hace falta cambiar código.

2. **low — El test de tmux de 1.1 y 4.1 probablemente pasa sin ejercitar nada.**
   - Al fallar el parseo tmux, termwiz re-alimenta el texto del error a un parser que sigue en DCS. Lo más probable es que no salga ninguna acción kitty.
   - La garantía real la dan los tests de claves por defecto (sin registro o con registro distinto → sin `Reply`). Esos ya están en 1.1 y 3.1.
   - Se puede mantener, pero conviene no tomarlo como la prueba principal.

3. **low — Falta un nombre en la "Interface for the test-writer" de implementation.md.**
   - La lista no incluye `KittyGate::set_answer_queries` ni `TerminalSession::set_kitty_query_answers`, aunque §5/§6 y las tareas 3.2/4.1 los usan.
   - Corrección: agregarlos a la lista para que el test-writer no los invente.

4. **low — `emulator_touched` se activa al emitir, no al aplicar.**
   - Una colocación que el chequeo de pila descarta después igual activa el flag. El efecto es, como mucho, un `d=A` extra que llega al emulador y cuenta para el tope de deletes.
   - Es conservador y no tiene impacto realista. Basta con anotarlo.

VERDICT: APPROVED
