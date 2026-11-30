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

### D1. Process-wide cache keyed by transcript path

A `static` `Mutex<HashMap<PathBuf, ScanState>>` in `cost.rs` holds the state. `ScanState` stores the byte offset, the file identity, the running token sums, and the last effort. Both callers share one entry per file, so `get_cost` and `Stop` never double-count.

Lock scope: the lock covers one scan, so concurrent scans of one file serialize and cannot read the same range twice. Different files also serialize, which is acceptable because a scan after warm-up reads a few KB.

Alternatives:
- **Per-session cache in `AppState`.** Needs plumbing through the hook handler and `get_cost`, which receives only a path. A resumed session also gets a new transcript path, so a path key is the natural identity.
- **Offset stored in SQLite.** Survives restarts but needs a migration and keeps token sums in two places. Rejected as scope creep for a 0.3 to 0.8 s one-time cost.
- **A file-watcher feeding the totals.** Larger change and duplicates the transcript watchers. Rejected.

### D2. Reset detection by length and file identity

On each scan, read the file metadata. Reset to zero when the length is below the stored offset. On unix, also reset when the inode differs. Non-unix targets use the length check only, behind a `cfg(not(unix))` stub. This covers `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC` rewrites. A rewrite that ends longer than the old offset with the same inode is not detectable and counts as an append. FRI-633 assumes Claude Code replaces the file on GC, which changes the inode. Task 1.5 checks this on a synthetic rewrite only.

Alternatives:
- **Length only.** Misses a replacement that grows past the old offset.
- **Hash of the first N bytes.** Detects in-place rewrites but adds a read per scan. Rejected for now.

### D3. Complete lines only

The scan reads from the offset to end of file. It cuts at the last newline in the chunk and advances the offset to just past it. The remainder stays unread, so a line the agent is still writing is never parsed half-way or counted twice.

### D4. Parse prefilter on `usage` and `effort`

A line is parsed only if it contains the byte string `usage` or `effort`. Assistant records carry `message.usage`, and effort rides on assistant records, so the filter never drops a counted line. The `effort` clause keeps existing effort fixtures that lack `usage` working. The `api-request*` records (about a quarter of the file per FRI-626) are expected to skip parsing. Task 1.5 measures this on a synthetic file.

### D5. Bounded memory

The cache holds about 100 bytes per transcript. It evicts the oldest-touched entry beyond 64 entries. An evicted file costs one full read on its next scan, which equals today's behavior. The chunk read per scan is the appended range, read in a bounded loop of 1 MiB blocks so a first scan of a 900 MB file never holds the file in memory.

### D6. Seek-based tail read

`read_tail` opens the file, reads the length, seeks to `len - budget`, and reads to the end as bytes. It then converts lossily, drops bytes up to the first newline, and returns the rest. It reuses the seek pattern in `conversation.rs:75` (`continued_in`). When the file fits the budget, it returns the whole file.

```mermaid
flowchart TD
  A[Stop or get_cost] --> B{cache entry for path?}
  B -- no --> E[offset = 0, sums = 0]
  B -- yes --> C{len < offset or inode changed?}
  C -- yes --> E
  C -- no --> F[seek to offset]
  E --> F
  F --> G[read appended blocks, cut at last newline]
  G --> H{line contains usage or effort?}
  H -- yes --> I[parse JSON, add tokens, track effort]
  H -- no --> J[skip]
  I --> K[advance offset past last newline, store state]
  J --> K
```

## Risks / Trade-offs

- [Same-inode rewrite that grows past the old offset] -> Document the limit. the GC rewrite is assumed to replace the file.
- [Cache lock held during a slow first scan blocks a concurrent scan] -> Acceptable. The second caller then reads only the delta.
- [Totals drift if an earlier scan read a line later edited in place] -> Transcripts are append-only apart from rewrites, which the reset covers.
- [Lossy UTF-8 on the tail cut] -> The cut drops bytes up to the first newline, so a split character never reaches the result.

## Migration Plan

No data migration. The cache starts empty on launch. Rollback is a code revert.

## Open Questions

None.
