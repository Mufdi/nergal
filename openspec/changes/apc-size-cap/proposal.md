Linear: FRI-629

## Why

termwiz's parser collects the body of an APC string (`ESC _ ... ESC \`) in an unbounded `Vec<u8>`. A program that prints `ESC _ X` and then gigabytes without a terminator grows Nergal's memory until it runs out. Any APC does this, kitty or not. Since FRI-624, Nergal also feeds every PTY read to a second `vtparse` parser that collects APC data, so the growth happens twice.

## What Changes

- A small byte guard runs on every PTY read before the bytes reach either parser. It tracks APC state across reads and counts the body bytes the parser would keep.
- When an APC body reaches the cap, the guard replaces that byte with CAN (`0x18`) and drops the rest of the body. The parser ends the APC and returns to ground state.
- Termwiz and the side collector both receive the guarded bytes, so they stay aligned by construction.
- The cap is 96 MiB per APC body. It sits above the largest single-APC kitty transfer the kitty gate accepts, so chunked and unchunked images keep working.
- Text after the oversized APC renders as usual.
- No fork of wezterm or termwiz. The cap lives entirely in Nergal.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: adds a requirement that bounds the body of any APC string before parsing, and keeps the side collector aligned with termwiz.

## Impact

- New module `src-tauri/src/terminal/apc_guard.rs` with its tests.
- `src-tauri/src/terminal/session.rs`: `advance_bytes` runs the guard once and gives the result to both parsers.
- Memory per terminal session drops from unbounded to at most the cap, times two parsers.
- No change to the kitty gate, its lifetime caps, or any user-facing setting.
