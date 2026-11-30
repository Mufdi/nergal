# Review: incremental-transcript-reads (FRI-633)

## Adversarial review

Alcance: `git diff main...HEAD` en `src-tauri/src/agents/claude_code/cost.rs`, `src-tauri/src/mcp/summary/mod.rs`, `cost_scan_tests.rs` y `read_tail_tests.rs`.

### Hallazgos

1. **Important: el test de eviction vuelve flaky a los otros tests de scan.**
   - Ubicación: `src-tauri/src/agents/claude_code/cost_scan_tests.rs:518` (`cache_evicts_the_oldest_touched_beyond_the_cap`), contra el cache global de `src-tauri/src/agents/claude_code/cost.rs:103` y la eviction de `cost.rs:126-134`.
   - Defecto: el test inserta 70 slots en el `SCAN_CACHE` del proceso. Cada inserción sobre el cap desaloja el slot más viejo.
   - Los slots más viejos son de los otros tests de scan, que corren en paralelo en el mismo proceso.
   - Si un test pierde su slot entre dos scans, el segundo scan relee el archivo entero. Entonces su aserción falla.
   - Ejemplo: `second_scan_ignores_bytes_before_the_offset` espera 300 y recibe 1100. `shrunk_file_resets_to_zero` recibe `None` en `cached_offset`.
   - Evidencia: `cargo test --lib cost -- --test-threads 32` falló en 24 de 300 corridas y en 13 de 200.
   - Fallaron siete tests distintos: `replaced_file_with_a_new_inode_resets_to_zero` (9 veces), `shrunk_file_resets_to_zero`, `final_record_without_a_newline_counts`, `complete_unterminated_record_is_not_counted_twice_after_its_newline`, `single_usage_line_over_one_block_matches_reference`, `multi_block_file_matches_reference_through_both_entry_points` y `missing_file_after_a_scan_yields_an_empty_scan_and_drops_the_entry`.
   - Con `--skip cache_evicts` fallaron 0 de 200 corridas. La causa queda aislada.
   - Escenario concreto: CI corre `cargo test` con un thread por core. Un PR sin relación con el cost scan falla al azar.
   - El código de producción no tiene el defecto. El problema es el estado global compartido entre tests.
   - Fix: mover el map y la eviction a un `struct ScanCache` con `fn slot_for(&self, path)`. Producción usa una instancia `static`.
   - El test de eviction construye su propia instancia y no toca el cache global.
   - Alternativa más chica: un `static SCAN_TEST_LOCK: Mutex<()>` que tomen todos los tests que llaman a `scan_transcript`.
   - El archivo de tests está bloqueado en `handoff/.red-tests`. El fix requiere actualizar ese hash y dejarlo registrado en `evidence.md`.

### Verificado sin defecto

- **Equivalencia con un full read.** El corte por `\n`, el `\r` final y las líneas UTF-8 inválidas coinciden con `BufRead::lines()`. `serde_json` acepta el `\r` como whitespace.
- **Registro final sin newline.** Un prefijo estricto de un objeto JSON nunca es un objeto válido. Un registro escrito en varios `write` no se cuenta antes de tiempo.
- **Newline tardío.** El `\n` que llega después de un registro consumido produce una línea vacía y no suma.
- **`/compact`, `/clear` y resume.** `/compact` agrega registros al mismo archivo. `/clear` y un resume con otro session id usan otro path y otro slot. Un resume sobre el mismo archivo es un append.
- **Transcripts de sub-agents.** El `Stop` escanea solo el `transcript_path` principal, igual que antes. Los sidechain del mismo archivo cuentan igual en ambos algoritmos.
- **Locks.** El map lock nunca cubre I/O ni se toma con un entry lock tomado (`cost.rs:111-137`, `cost.rs:251-277`). `scan_transcript` es síncrono, así que ningún lock cruza un `.await`.
- **Concurrencia `Stop` y `get_cost`.** Los dos serializan en el entry lock. El segundo lee solo el delta. Una eviction durante un scan solo cuesta un full read extra.
- **Poison.** Entre `apply_line` (`cost.rs:220`) y el commit del offset (`cost.rs:223`) no hay I/O ni una fuente realista de panic. La recuperación con `into_inner` no expone un estado a medias en la práctica.
- **Memoria y CPU.** El pico es 1 MiB más la línea más larga, igual que `lines()`. `drain` mueve menos de un bloque por iteración. El cache se limita a 64 slots de unos 100 bytes.
- **Rename con el mismo largo.** El archivo nuevo tiene otro inode, porque el viejo sigue vivo durante el rename. El scan resetea.
- **No unix.** La identidad es `None` y solo detecta el shrink. D2 lo documenta, y Windows está congelado.
- **Casts.** `consumed as u64`, `budget as u64` y `window as usize` no truncan en 32 bits. `window` nunca supera `budget`.
- **`read_tail`.** Para UTF-8 válido, el resultado coincide con el algoritmo previo en todas las ramas, incluido `budget == 0` y una ventana sin newline. El largo fijado evita superar el budget si el archivo crece.
- **Acceso a archivos.** El cambio no abre paths nuevos. El scan solo lee el path que ya recibían el hook `Stop` y `get_cost`.

**Veredicto: el código de producción es correcto; corregir el test de eviction flaky antes de mergear.**
