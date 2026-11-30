## Revisión del plan FRI-633, ronda 3

### Estado de los hallazgos de la ronda 2

Los cinco hallazgos quedan resueltos:

- **Referencia sin cache.** `full_scan_reference` queda como referencia, y la task 1.6 ya no compara el cache consigo mismo.
- **`touched` y orden de locks.** `touched` vive en `CacheSlot`, y el orden de locks está documentado en D1 y en la task 1.2.
- **Seam de error.** El seam `scan_from<R: Read + Seek>` permite inyectar un error de lectura.
- **Origen del largo.** El largo y el inode salen de `file.metadata()` del handle abierto, como pide D2.
- **Remanente final.** El spec "Cost scan line handling" ya coincide con el plan.

Revisé el código: los únicos callers son `hooks/server.rs:1271` y `commands/tasks_costs.rs:55`. El algoritmo vigente de `cost.rs:79-130` y de `mod.rs:186-198` coincide con lo que describe el plan.

### Hallazgos nuevos

1. **Medium: ningún test prueba que el segundo scan lea solo lo agregado** (task 1.1; spec "Incremental scan equals a full scan").
   - Tras un full read, el offset cacheado también es igual al largo del archivo.
   - Por eso la aserción "cached offset equals bytes consumed" pasa igual aunque cada scan resetee.
   - Ejemplo: una regresión que no guarde `identity` resetea siempre, y todos los tests siguen verdes.
   - Sería un fallo silencioso del objetivo de performance, que es el motivo del cambio.
   - Fix: escanear el archivo y reescribir in-place un valor de la línea 1, sin cambiar el largo ni el inode.
   - Luego se agrega una línea y se vuelve a escanear.
   - El total debe ignorar la reescritura, y así diferir de `full_scan_reference`. Eso demuestra que el scan fue incremental.
   - Otra opción: un reader que cuente bytes inyectado en el camino de `scan_transcript`.

2. **Low: el offset que se commitea por bloque no está definido con precisión** (D5b; `implementation.md` § Cost scan).
   - Hay que commitear el final de la última línea consumida, no el final del bloque leído.
   - Si se usa el final del bloque y falla el bloque 2, la línea partida en el carry se pierde para siempre.
   - Fix: escribirlo explícitamente en D5b.
   - Además, el test de error debe usar una línea con usage que cruce el límite entre bloque 1 y bloque 2.

### Verificado sin defecto

- **Remanente consumido.** Un remanente JSON válido se consume una sola vez. El `\n` que llega después es una línea vacía y no suma.
- **Concurrencia.** Si un slot se desaloja o se reinserta durante un scan, el estado queda consistente. El único costo es una lectura completa extra.
- **`read_tail`.** El corte en el primer `\n` y la rama sin newline coinciden con `mod.rs:193-197`.
- **Tests en paralelo.** Hay unos 17 tests de scan con paths únicos, menos que las 64 entradas. No hay flakiness por desalojo.
- **Seguridad.** La memoria se acota a 1 MiB más la línea más larga. El cache se limita a 64 entradas, y no se accede a archivos nuevos.
- **Rollback.** Basta revertir el código, sin migración. El gating `cfg(unix)`/`cfg(not(unix))` está correcto.

Las dos correcciones tocan solo la redacción de D5b y de la task 1.1. El diseño no cambia.

VERDICT: REVISE
