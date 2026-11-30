## Context

`scan_transcript` (`cost.rs:79`) parses every line of the transcript on each `Stop`. `get_cost` calls it too. Transcripts reach hundreds of MB, so each turn costs 0.3 to several seconds. `read_tail` (`mcp/summary/mod.rs:186`) loads the whole file to keep the last 48,000 bytes. See the proposal for the motivation.

## Goals / Non-Goals

**Goals:**
- Cost per `Stop` depends on the bytes appended, not on file size.
- Totals and last effort match a full read.
- `read_tail` memory depends on the budget, not on file size.

**Non-Goals:**
- No persistence of the offset across app restarts. The first scan after a restart reads the whole file once.
- No change to `parse_cost_line`, `parse_cost_from_transcript` signatures, or the DB cost row.
- No streaming watcher. Scans stay pull-based on `Stop` and `get_cost`.

## Decisions

### D1. Process-wide cache keyed by transcript path, one lock per entry

A `static` `Mutex<HashMap<PathBuf, CacheSlot>>` in `cost.rs` holds the entries, where `CacheSlot { state: Arc<Mutex<ScanState>>, touched: u64 }`. The `touched` counter lives beside the `Arc`, so picking an eviction victim never locks an entry. The map lock covers only lookup and insert. A scan clones the `Arc`, drops the map lock, then locks the entry for the file I/O. Lock order: never take the map lock while holding an entry lock. Removal of a missing file's entry happens after the entry lock is released. Without this order, a 900 MB first scan holding an entry lock could block every session or deadlock with `std::sync::Mutex`. Scans of different transcripts run in parallel, and scans of one file serialize so they never read the same range twice. `ScanState` stores the byte offset, the file identity (inode), the running token sums and the last effort. The hook handler runs synchronously inside `tokio::spawn` (`hooks/server.rs:~370`), so a global lock around I/O would stall unrelated sessions.

In practice the concurrent callers are two `Stop` events for one session. `get_cost` has no caller in `src/`, so it is a secondary reader.

Alternatives:
- **One global lock around the scan.** Simplest, but serializes I/O across sessions on tokio worker threads. Rejected.
- **Per-session cache in `AppState`.** Needs plumbing through the hook handler and `get_cost`, which receives only a path. A resumed session also gets a new transcript path, so a path key is the natural identity.
- **Offset stored in SQLite.** Survives restarts but needs a migration and keeps token sums in two places. Rejected as scope creep for a 0.3 to 0.8 s one-time cost.
- **A file-watcher feeding the totals.** Larger change and duplicates the transcript watchers. Rejected.

### D2. Reset detection by length and file identity

Open the file, then read identity and length from the opened handle with `file.metadata()`. A `stat` on the path before opening could describe a different file than the one read. Reset to zero when the length is below the stored offset. On unix, also reset when the inode differs. Non-unix targets use the length check only, behind a `cfg(not(unix))` stub. This covers `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC` rewrites. A rewrite that ends longer than the old offset with the same inode is not detectable and counts as an append. FRI-633 assumes Claude Code replaces the file on GC, which changes the inode. Task 1.5 checks this on a synthetic rewrite only.

Alternatives:
- **Length only.** Misses a replacement that grows past the old offset.
- **Hash of the first N bytes.** Detects in-place rewrites but adds a read per scan. Rejected for now.

### D3. Complete lines, plus a valid unterminated final record

A full read today counts a last record that has no newline. The test helper `write_transcript` joins lines with newlines and leaves none. The test `scan_transcript_cost_equals_parse_cost_from_transcript` expects 107 tokens that include that last record. The scan therefore cuts at the last newline, then tries the trailing segment. If the segment parses as a JSON object, the scan counts it and advances the offset past it. A truncated object is never valid JSON, so a half-written line stays unread. When the newline arrives later, the scan sees an empty line and ignores it, so nothing counts twice.

Alternatives:
- **Consume only newline-terminated lines.** Breaks the existing test and drops a final record that a full read counts. Rejected.
- **Count the unterminated record but keep the offset before it.** Needs separate pending sums that the next scan removes and recomputes. More state for no gain. Rejected.

### D4. Parse prefilter on `usage` and `effort`

A line is parsed only if it contains the byte string `usage` or `effort`. Assistant records carry `message.usage`, and effort rides on assistant records, so the filter never drops a counted line. The `effort` clause keeps existing effort fixtures that lack `usage` working. The `api-request*` records (about a quarter of the file per FRI-626) are expected to skip parsing. Task 1.5 measures this on a synthetic file.

### D5. Bounded memory

The cache holds about 100 bytes per transcript and evicts the oldest-touched entry beyond 64 entries. An evicted file costs one full read, which equals today's behavior.

The scan reads 1 MiB blocks and carries the unconsumed remainder to the next block. A line longer than a block, such as a `tool_result` or a base64 image, makes the buffer grow until its newline arrives. The memory bound is therefore 1 MiB plus the longest line, not 1 MiB. Today `lines()` holds the same longest line, so the peak does not rise.

### D5b. Atomic commit and strict UTF-8

The scan commits the offset and the sums together after each processed block. The committed offset is the end of the last consumed line, not the end of the block read. A partial line carried past the block boundary stays uncommitted, so the next scan rereads it. If a read fails, the scan discards the uncommitted rest and returns the last committed state. The next scan resumes from that offset. Lines are decoded with `std::str::from_utf8`. A line that is not valid UTF-8 is skipped, as `lines()` does today, so totals stay equal.

### D6. Seek-based tail read

`read_tail` opens the file, reads the length, seeks to `len - budget`, and reads as bytes. It limits the read with `take(budget)` pinned to the length it read, so a file that grows between the length call and the read cannot exceed the budget. It drops bytes up to the first newline, then decodes the rest with `from_utf8_lossy` (a cut inside a multibyte character falls before the first newline and is dropped). It reuses the seek pattern in `conversation.rs:75` (`continued_in`). When the file fits the budget, it returns the whole file.

```mermaid
flowchart TD
  A[Stop or get_cost] --> B{cache entry for path? map lock only}
  B -- no --> E[offset = 0, sums = 0]
  B -- yes --> C{len < offset or inode changed?}
  C -- yes --> E
  C -- no --> F[seek to offset]
  E --> F
  F --> G[read blocks, carry remainder, commit offset and sums per block]
  G --> H{line contains usage or effort?}
  H -- yes --> I[parse JSON, add tokens, track effort]
  H -- no --> J[skip]
  I --> K[advance offset past last newline, store state]
  J --> K
```

## Risks / Trade-offs

- [Same-inode rewrite that grows past the old offset] -> Document the limit. the GC rewrite is assumed to replace the file.
- [Per-entry lock held during a slow first scan blocks a second Stop of the same session] -> Acceptable. The second caller then reads only the delta.
- [Totals drift if an earlier scan read a line later edited in place] -> Transcripts are append-only apart from rewrites, which the reset covers.
- [Tail cut inside a multibyte character] -> The cut drops bytes up to the first newline, so a split character never reaches the result. The old code panicked there, so this is a fix.

## Migration Plan

No data migration. The cache starts empty on launch. Rollback is a code revert.

## Open Questions

None.

## Revision 1: iprev round 1

- D1: one `Arc<Mutex<ScanState>>` per path. The map lock covers lookup and insert only. Reason: a global lock serialized I/O of different transcripts inside tokio tasks.
- D3: a valid JSON object without a trailing newline is counted, and the offset advances past it. Reason: the existing test expects 107 tokens from an unterminated last record, and a full read counts it.
- D5: lines longer than a block carry across blocks. The real bound is 1 MiB plus the longest line.
- D5b (new): offset and sums commit together per block, and invalid UTF-8 lines are skipped. Reason: undefined I/O error behavior, and totals must equal `lines()`.
- D6: `take(budget)` pinned to the length read. Equivalence with the old `read_tail` holds only for valid UTF-8 cut on an ASCII byte, since the old code panics or fails elsewhere.
- Test seams: `needs_parse(&[u8]) -> bool` and a test-visible cached offset. Reason: tests must observe parsing and bytes read.

## Revision 2: iprev round 2

- Reference scan: the previous algorithm stays as `#[cfg(test)] fn full_scan_reference(path)` with no cache. Every "equals a full read" test compares against it. Reason: `parse_cost_from_transcript` now goes through the cache, so comparing it with `scan_transcript` compares the cache with itself.
- D1: `touched` moved from `ScanState` into `CacheSlot` beside the `Arc`. The lock order is documented: no map lock while holding an entry lock.
- D2: identity and length come from `file.metadata()` on the opened handle.
- Read-error seam: a generic core `scan_from<R: Read>(reader, &mut ScanState)` lets a test reader fail after N bytes.
- D3 wording: the scan consumes an unterminated object only if it passes `needs_parse`. An object with neither `usage` nor `effort` carries no tokens, so totals match.

## Revision 3: iprev round 3

- D5b: the committed offset is the end of the last consumed line, not the end of the block read.
- Incremental proof: a new scenario rewrites line 1 in place without changing length or inode, appends a line, and scans again. The total ignores the rewrite and differs from `full_scan_reference`, which proves the second scan did not reread old bytes. A cached offset alone cannot prove this, since it also equals the file length after a full read.
- Read-error test: the usage line crosses the block-1 and block-2 boundary, so the test proves the carried partial line is reread after the error.
