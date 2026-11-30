Linear: FRI-633

## Why

Two frequent paths read the whole transcript. The `Stop` cost scan parses every line of a file that grows without bound. The summary `read_tail` loads the whole file to keep 48 KB. Cost per turn and peak memory should not grow with transcript size.

## What Changes

- The cost scan keeps a per-file offset and reads only bytes appended since the last scan. The total equals a full read.
- A file that shrinks or is replaced resets the scan to zero.
- The scan leaves a trailing partial line unread until its newline arrives.
- The scan skips JSON parsing for lines that cannot carry usage or effort.
- `read_tail` seeks to the end of the file and reads only the budget window.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-summary`: adds requirements for incremental cost scanning and for seek-based tail reads. The existing cost-keying requirement stays unchanged.

## Impact

- `src-tauri/src/agents/claude_code/cost.rs`: new scan cache and incremental `scan_transcript`.
- `src-tauri/src/mcp/summary/mod.rs`: `read_tail` rewritten with seek.
- `src-tauri/src/hooks/server.rs` and `src-tauri/src/commands/tasks_costs.rs`: callers keep their signatures.
- No schema, IPC, or frontend change.

Ceremony: standard. One module family, one real decision (cache placement), no deep cross-module work.
