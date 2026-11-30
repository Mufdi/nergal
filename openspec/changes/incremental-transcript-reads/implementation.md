# Implementation Plan: incremental-transcript-reads

> Grounded in the FRI-633 worktree, symbols verified 2026-11-30. Behavior checked for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

- `scan_transcript(path: &Path) -> TranscriptScan` is at `src-tauri/src/agents/claude_code/cost.rs:79`. It opens the file, iterates `BufReader::lines()`, and parses each line with `serde_json::from_str::<Value>`. A missing file returns the default scan.
- `TranscriptScan { cost: CostSummary, last_effort: Option<String> }` is at `cost.rs:~72`. `cost` is built by `summary.with_cost()` after summing the four token fields.
- `parse_cost_from_transcript` (`cost.rs:57`) is `scan_transcript(path).cost`, so after this change it goes through the cache and cannot serve as a reference. `get_cost` (`commands/tasks_costs.rs:53`) calls it.
- The `Stop` handler calls `scan_transcript` at `hooks/server.rs:1271`. It uses `scan.cost` at `:1272` and `scan.last_effort` at `:1302`.
- `assistant_effort` (`cost.rs:68`) accepts only `type == "assistant"` records. Effort test fixtures at `cost.rs:~270` have no `usage` key, for example `{"type":"assistant","effort":"high"}`. The prefilter must therefore accept `effort` as well as `usage`.
- `write_transcript` (`cost.rs:~260-264`) joins lines with `\n` and writes no trailing newline. The existing test at `cost.rs:~306` expects 107 input tokens and effort `low` from the last, unterminated record.
- `get_cost` has no caller in `src/`. The concurrent case in practice is two `Stop` events.
- Existing scan tests live at `cost.rs:270-333`: effort wins last, none without effort, malformed trailing line skipped, user-record effort ignored, cost equals `parse_cost_from_transcript`, missing file. They must stay green.
- `cost.rs` imports `BufRead, BufReader, File, Path` at lines 2-4 and is marked `#![allow(dead_code)]` at line 1.
- `read_tail(path: &Path, budget: usize) -> Result<String>` is at `mcp/summary/mod.rs:186`. It calls `read_to_string`, then aligns to the next newline. Its caller is `mod.rs:64` with `TRANSCRIPT_BUDGET_BYTES = 48_000` (`mod.rs:37`). Tests at `mod.rs:238-254` cover the small file and the whole-last-lines cases.
- The seek pattern to reuse is `continued_in` in `agents/claude_code/conversation.rs:75-93` (`SeekFrom::Start(len.saturating_sub(...))`, `read_to_end`, `from_utf8_lossy`).
- Callers outside `cost.rs` use only `scan_transcript` and `parse_cost_from_transcript`. No other call site exists.

## Execution order

1. `cost.rs`: Red tests for the six scan scenarios, then the cache and incremental scan.
2. `mcp/summary/mod.rs`: Red tests for the tail scenarios, then the seek-based `read_tail`.
3. Full check.

## Per-section plan

### Cost scan (`cost.rs`)

- Add a private `ScanState { offset: u64, identity: Option<u64>, summary: CostSummary, last_effort: Option<String> }` and `CacheSlot { state: Arc<Mutex<ScanState>>, touched: u64 }`. Hold `static SCAN_CACHE: Mutex<HashMap<PathBuf, CacheSlot>>` through `std::sync::{Arc, LazyLock, Mutex}`. Lock the map only to look up or insert the slot, update `touched` there, clone the `Arc`, then drop the map lock. Lock order: never take the map lock while holding an entry lock. Lock the entry for the I/O. Recover poisoned locks with `into_inner` rather than `unwrap`. The hook handler runs this synchronously inside `tokio::spawn` (`hooks/server.rs:~370`), so a global I/O lock would stall other sessions.
- Identity: `#[cfg(unix)]` returns `Some(metadata.ino())` through `std::os::unix::fs::MetadataExt`. `#[cfg(not(unix))]` returns `None`. This keeps the Windows check green.
- `scan_transcript`: open the file, take identity and length from `file.metadata()` on that handle, and delegate to the generic core `scan_from<R: Read + Seek>(reader, &mut ScanState)`. Reset the entry when `len < offset` or the identity differs, seek to the offset, then loop over 1 MiB blocks. Append each block to a carry buffer. Extract every line ended by a newline, leaving the remainder in the buffer. A line longer than a block grows the buffer until its newline arrives, so the memory bound is 1 MiB plus the longest line. After the last block, treat the remainder as a final record: parse it only if it passes `needs_parse`, and consume it only if it is a valid JSON object. A consumed remainder advances the offset to end of file. An unconsumed one leaves the offset before it.
- Commit the offset and the sums together after each processed block. The committed offset is the end of the last consumed line, not the end of the block read. On a read error, stop, keep the last committed state, and return it.
- Decode each line with `std::str::from_utf8` and skip invalid lines, matching `lines()`.
- Test seams: extract `fn needs_parse(line: &[u8]) -> bool` (contains `usage` or `effort`). Add a `#[cfg(test)]` accessor that returns the cached offset for a path, so tests assert bytes consumed.
- Per line: skip unless `needs_parse`. Then parse and run the existing `assistant_effort` and token-summing logic, moved into a helper that adds into `ScanState`.
- Eviction: when the map exceeds 64 entries, remove the slot with the smallest `touched`, read from the slot without locking its entry.
- A scan that finds the file missing returns the default scan. It releases the entry lock first, then takes the map lock to remove the slot.
- Test seams: `#[cfg(test)] fn full_scan_reference(path) -> TranscriptScan` keeps today's `BufReader::lines()` algorithm with no cache. Tests that assert equality compare against it. A test reader implementing `Read` fails after N bytes to exercise `scan_from`.

### Tail read (`mcp/summary/mod.rs`)

- Rewrite `read_tail`: open, read `len`, return the whole file as text when `len <= budget`. Otherwise seek to `len - budget`, read through `take(budget)` pinned to that `len`, find the first `\n`, and return the lossy text after it. If no newline exists in the window, return the lossy window as the old code did.
- Keep the signature and the caller unchanged.
- Equivalence holds only for valid UTF-8 with the cut on an ASCII byte. The old code panics on a non-boundary slice (`mod.rs:~188-197`) and fails on invalid UTF-8 through `read_to_string`. The new code cuts on bytes, then drops to a newline, so it never splits a character.

## Per-phase risk

- Cost scan, wrong totals after an append mid-line: the newline cut, the unterminated-record rule, and the truncated-line test cover it.
- Cost scan, a line larger than a block: the carry buffer and the single >1 MiB line test cover it.
- Cost scan, I/O error midway: per-block commit and the error test cover it.
- Cost scan, cache poisoned by a panic: lock recovery with `into_inner` keeps scans working.
- Cost scan, cross-platform build: the inode helper is `cfg(unix)` with a `cfg(not(unix))` stub, so `windows-check` stays green.
- Tail read, behavior drift: a property-style test compares the new result against a non-panicking copy of the old algorithm on generated ASCII files.
