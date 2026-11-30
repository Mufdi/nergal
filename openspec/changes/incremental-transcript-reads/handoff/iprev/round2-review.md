## Revisión del plan FRI-633, ronda 2

### Estado del feedback de la ronda 1

Los nueve hallazgos anteriores quedan resueltos: D3 (record final sin newline), carry buffer entre bloques, lock por entrada, commit atómico por bloque, `from_utf8` estricto, alcance de la equivalencia de `read_tail`, `take(budget)`, seams de test y task 3.5 reescrita. Lo verifiqué contra `cost.rs:79-131`, `cost.rs:260-333` y `mcp/summary/mod.rs:186-198`.

### Hallazgos nuevos

1. **Medium: el test de equivalencia queda tautológico** (`cost.rs:306-322`, task 1.6, task 3.5, spec "equal to a fresh full scan").
   - `parse_cost_from_transcript` ahora pasa por el mismo cache que `scan_transcript`.
   - El test existente compara el cache consigo mismo: la segunda llamada devuelve el estado guardado, con delta cero.
   - La task 3.5 usa esa misma comparación como prueba de "full read". No prueba nada.
   - Fix: conservar el algoritmo actual como `#[cfg(test)] fn full_scan_reference(path)` sin cache.
   - Todos los escenarios "equal to a full read" deben compararse contra esa referencia.

2. **Medium: `touched` dentro de `ScanState` obliga a lockear entradas bajo el map lock** (D1, D5, `implementation.md` § Cost scan).
   - Para elegir la entrada a desalojar, hay que leer `touched` de cada entrada con el map lock tomado.
   - Si una entrada está en un primer scan de 900 MB, el map lock queda retenido y todas las sesiones se bloquean.
   - "Remove entry on missing file" puede tomar el map lock con el lock de la entrada ya tomado. Eso invierte el orden y permite un deadlock con `std::sync::Mutex`.
   - Fix: guardar `touched` junto al `Arc` en el map y actualizarlo en el lookup.
   - Fix: documentar el orden de locks: nunca tomar el map lock con un lock de entrada retenido.

3. **Low: el test de error de lectura no tiene seam** (task 1.1, spec "Read error keeps the last committed state").
   - Con un `File` real no se puede inyectar un error en el bloque 2.
   - Fix: un core genérico `scan_from<R: Read>(reader, &mut ScanState)` y un reader de test que falle tras N bytes.

4. **Low: falta precisar de dónde salen la identidad y el largo** (D2).
   - Si se hace `stat` sobre el path y después `open`, un reemplazo entre ambos lee el archivo nuevo desde el offset viejo.
   - Se corrige en el scan siguiente, pero mientras tanto un costo erróneo llega a la fila de la DB.
   - Fix: abrir primero y usar `file.metadata()` del handle para `len` e inode.

5. **Low: el spec contradice al plan sobre el remanente final** (spec "Cost scan line handling" frente a `implementation.md`).
   - Según el plan, un objeto sin newline y sin `usage`/`effort` no pasa `needs_parse` y no se consume.
   - El spec dice que se consume "a valid JSON object left without a newline".
   - Los totales no cambian. Basta con alinear la redacción del spec.

### Aspectos verificados sin defecto

- **D3 y el doble conteo.** Un prefijo truncado de un objeto JSON nunca es un objeto válido. El newline que llega después produce una línea vacía, así que nada se cuenta dos veces.
- **Desalojo o borrado durante un scan.** Si una entrada se desaloja o se borra mientras otro scan retiene su `Arc`, ese estado queda huérfano pero consistente. Solo cuesta una lectura completa más.
- **`total_usd`.** Se recalcula desde las sumas en cada retorno, así que el float coincide con el cálculo actual.
- **`read_tail`.** El corte exacto en un `\n` coincide con `raw[start..].find('\n')`. La rama sin newline devuelve la ventana lossy, como el código viejo en los casos donde no hacía panic.
- **Seguridad.** La memoria queda acotada a 1 MiB más la línea más larga. No se agrega acceso a archivos nuevos.
- **Rollback.** Basta revertir el código, sin migración. El gating `cfg(unix)`/`cfg(not(unix))` está bien.

Los dos medium se corrigen con poco trabajo, pero afectan la verificación de la equivalencia y la integridad de los locks.

VERDICT: REVISE
