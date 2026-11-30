## 1. Incremental cost scan

- [ ] 1.1 Test (Red): in `cost.rs`, add tests for: incremental equals full scan and the cached offset equals the bytes consumed; effort survives a scan with no new effort; shrunk file resets; replaced file (new inode, unix only) resets; final valid record without a newline counts; truncated trailing line is not consumed and counts once when completed; a complete unterminated record is not counted twice after its newline arrives; a single usage line over 1 MiB; an invalid UTF-8 line is skipped; a read error after block 1 keeps the block-1 state and resumes without double counting; missing file yields an empty scan. Each test uses a unique temp path.
- [ ] 1.2 Add `ScanState` and the path-keyed `SCAN_CACHE` of `Arc<Mutex<ScanState>>` with a 64-entry oldest-touched eviction (`cost.rs`). The map lock covers lookup and insert only.
- [ ] 1.3 Add the file identity helper with `cfg(unix)` inode and `cfg(not(unix))` stub (`cost.rs`).
- [ ] 1.4 Rewrite `scan_transcript`: reset on shrink or identity change, read 1 MiB blocks with a carry buffer, consume complete lines and a valid unterminated final object, decode with `from_utf8`, commit offset and sums per block, and discard the uncommitted rest on error.
- [ ] 1.5 Extract `fn needs_parse(&[u8]) -> bool` and test it: true for `usage` and `effort`, false for an `api-request` style line. Test a multi-block file larger than 1 MiB against a full read.
- [ ] 1.6 Confirm the existing scan tests at `cost.rs:~270-333` still pass, including the 107-token test.

## 2. Seek-based tail read

- [ ] 2.1 Test (Red): in `mcp/summary/mod.rs`, add tests for: large ASCII file equals a non-panicking copy of the old algorithm; budget cut inside a multibyte character yields valid text starting at a line boundary; small file returned whole (existing).
- [ ] 2.2 Rewrite `read_tail` with open, length, seek to `len - budget`, a `take(budget)` read pinned to that length, and a drop to the first newline.

## 3. Verification

- [ ] 3.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [ ] 3.2 `cd src-tauri && cargo test`
- [ ] 3.3 `cd src-tauri && cargo fmt --check`
- [ ] 3.4 `npx tsc --noEmit`
- [ ] 3.5 Check the status-bar cost against a full read through the scan test that compares totals with `parse_cost_from_transcript` on a grown file. `get_cost` has no caller in `src/`, so no UI path exercises it.
- [ ] 3.6 Comment audit: `git diff -U0 main | grep -nE '^\+\s*(#|//|/\*|\*)'` and confirm each added comment explains a why.
