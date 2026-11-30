# Implementation Plan: incremental-transcript-reads

> Grounded in the FRI-633 worktree, symbols verified 2026-11-30. Behavior checked for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

- `scan_transcript(path: &Path) -> TranscriptScan` is at `src-tauri/src/agents/claude_code/cost.rs:79`. It opens the file, iterates `BufReader::lines()`, and parses each line with `serde_json::from_str::<Value>`. A missing file returns the default scan.
- `TranscriptScan { cost: CostSummary, last_effort: Option<String> }` is at `cost.rs:~72`. `cost` is built by `summary.with_cost()` after summing the four token fields.
- `parse_cost_from_transcript` (`cost.rs:57`) is `scan_transcript(path).cost`. `get_cost` (`commands/tasks_costs.rs:53`) calls it.
- The `Stop` handler calls `scan_transcript` at `hooks/server.rs:1271`. It uses `scan.cost` at `:1272` and `scan.last_effort` at `:1302`.
- `assistant_effort` (`cost.rs:68`) accepts only `type == "assistant"` records. Effort test fixtures at `cost.rs:~270` have no `usage` key, for example `{"type":"assistant","effort":"high"}`. The prefilter must therefore accept `effort` as well as `usage`.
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

- Add a private `ScanState { offset: u64, identity: Option<u64>, summary: CostSummary, last_effort: Option<String>, touched: u64 }`. Hold `static SCAN_CACHE: Mutex<HashMap<PathBuf, ScanState>>` through `std::sync::{LazyLock, Mutex}`. Recover a poisoned lock with `into_inner` rather than `unwrap`.
- Identity: `#[cfg(unix)]` returns `Some(metadata.ino())` through `std::os::unix::fs::MetadataExt`. `#[cfg(not(unix))]` returns `None`. This keeps the Windows check green.
- `scan_transcript`: lock the cache, read metadata, reset the entry when `len < offset` or the identity differs, seek to the offset, read blocks of 1 MiB into a buffer, process only up to the last newline, advance the offset by the consumed bytes, then return `TranscriptScan` from the stored sums with `with_cost()`.
- Per line: skip unless the bytes contain `usage` or `effort`. Then parse and run the existing `assistant_effort` and token-summing logic, moved into a helper that adds into `ScanState`.
- Eviction: when the map exceeds 64 entries, remove the entry with the smallest `touched` counter.
- A scan that finds the file missing returns the default scan and removes any cached entry.

### Tail read (`mcp/summary/mod.rs`)

- Rewrite `read_tail`: open, read `len`, return the whole file as text when `len <= budget`. Otherwise seek to `len - budget`, `read_to_end` into bytes, find the first `\n`, and return the lossy text after it. If no newline exists in the window, return the lossy window as the old code did.
- Keep the signature and the caller unchanged.
- Equivalence: the old code cut at a byte index that could split a character and would panic on a non-boundary slice. The new code cuts on bytes, then drops to a newline, so it never splits a character in the output.

## Per-phase risk

- Cost scan, wrong totals after an append mid-line: the newline cut and the partial-line test cover it.
- Cost scan, cache poisoned by a panic: lock recovery with `into_inner` keeps scans working.
- Cost scan, cross-platform build: the inode helper is `cfg(unix)` with a `cfg(not(unix))` stub, so `windows-check` stays green.
- Tail read, behavior drift: a property-style test compares the new result against the old whole-file algorithm on a generated file.
