## 1. Incremental cost scan

- [ ] 1.1 Test (Red): in `cost.rs`, add tests for: incremental equals full scan; effort survives a scan with no new effort; shrunk file resets; replaced file (new inode, unix only) resets; partial last line not consumed until its newline; lines without `usage` or `effort` skip parsing; missing file yields an empty scan. Each test uses a unique temp path.
- [ ] 1.2 Add `ScanState` and the path-keyed `SCAN_CACHE` with a 64-entry oldest-touched eviction (`cost.rs`).
- [ ] 1.3 Add the file identity helper with `cfg(unix)` inode and `cfg(not(unix))` stub (`cost.rs`).
- [ ] 1.4 Rewrite `scan_transcript` to reset on shrink or identity change, read from the offset in 1 MiB blocks, consume complete lines only, and prefilter on `usage` or `effort` before parsing.
- [ ] 1.5 Add a test that a `usage`-free `api-request` style line is not parsed, and one that reads a multi-block file larger than 1 MiB with the same totals as a full read.
- [ ] 1.6 Confirm the existing scan tests at `cost.rs:270-333` still pass.

## 2. Seek-based tail read

- [ ] 2.1 Test (Red): in `mcp/summary/mod.rs`, add tests for: large file equals the old whole-file algorithm; budget cut inside a multibyte character yields valid text starting at a line boundary; small file returned whole (existing).
- [ ] 2.2 Rewrite `read_tail` with open, length, seek to `len - budget`, byte read, drop to the first newline.

## 3. Verification

- [ ] 3.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [ ] 3.2 `cd src-tauri && cargo test`
- [ ] 3.3 `cd src-tauri && cargo fmt --check`
- [ ] 3.4 `npx tsc --noEmit`
- [ ] 3.5 Manual: open a long session, end two turns, and confirm the status bar cost rises by the turn cost and matches `get_cost` on the same path.
- [ ] 3.6 Comment audit: `git diff -U0 main | grep -nE '^\+\s*(#|//|/\*|\*)'` and confirm each added comment explains a why.
