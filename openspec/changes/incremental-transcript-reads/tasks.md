## 1. Incremental cost scan

- [x] 1.1 Test (Red): in `cost.rs`, first keep the previous algorithm as `#[cfg(test)] fn full_scan_reference(path)` with no cache. Then add tests, each comparing totals and effort against that reference, for: incremental equals full scan and the cached offset equals the bytes consumed; a second scan reads only appended bytes: scan the file, rewrite a value in line 1 in place with the same length and inode, append a line, scan again, and assert the total ignores the rewrite and differs from `full_scan_reference`; effort survives a scan with no new effort; shrunk file resets; replaced file (new inode, unix only) resets; final valid record without a newline counts; truncated trailing line is not consumed and counts once when completed; a complete unterminated record is not counted twice after its newline arrives; a single usage line over 1 MiB; an invalid UTF-8 line is skipped; a read error after block 1, with a usage line crossing the block-1 and block-2 boundary, keeps the state at the end of the last consumed line and resumes without double counting, using a test reader that fails after N bytes through the generic `scan_from` core; missing file yields an empty scan. Each test uses a unique temp path.
- [x] 1.2 Add `ScanState`, `CacheSlot { state: Arc<Mutex<ScanState>>, touched: u64 }` and the path-keyed `SCAN_CACHE` with a 64-entry oldest-touched eviction that reads `touched` without locking entries (`cost.rs`). The map lock covers lookup and insert only. Never take it while holding an entry lock.
- [x] 1.3 Add the file identity helper with `cfg(unix)` inode and `cfg(not(unix))` stub (`cost.rs`).
- [x] 1.4 Rewrite `scan_transcript` over a generic `scan_from<R: Read + Seek>` core. Take identity and length from `file.metadata()` on the opened handle. Reset on shrink or identity change, read 1 MiB blocks with a carry buffer, consume complete lines and a valid unterminated final object, decode with `from_utf8`, commit offset and sums per block, and discard the uncommitted rest on error.
- [x] 1.5 Extract `fn needs_parse(&[u8]) -> bool` and test it: true for `usage` and `effort`, false for an `api-request` style line. Test a multi-block file larger than 1 MiB against a full read.
- [x] 1.6 Confirm the existing scan tests at `cost.rs:~270-333` still pass, including the 107-token test. Its `parse_cost_from_transcript` comparison now uses `full_scan_reference`, not the cached path.

## 2. Seek-based tail read

- [x] 2.1 Test (Red): in `mcp/summary/mod.rs`, add tests for: large ASCII file equals a non-panicking copy of the old algorithm; budget cut inside a multibyte character yields valid text starting at a line boundary; small file returned whole (existing).
- [x] 2.2 Rewrite `read_tail` with open, length, seek to `len - budget`, a `take(budget)` read pinned to that length, and a drop to the first newline.

## 3. Verification

- [x] 3.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [x] 3.2 `cd src-tauri && cargo test`
- [x] 3.3 `cd src-tauri && cargo fmt --check`
- [x] 3.4 `npx tsc --noEmit`
- [x] 3.5 Check the status-bar cost against a full read through the scan test that compares totals with `full_scan_reference` on a grown file. `get_cost` has no caller in `src/`, so no UI path exercises it.
- [x] 3.6 Comment audit: `git diff -U0 main | grep -nE '^\+\s*(#|//|/\*|\*)'` and confirm each added comment explains a why.
