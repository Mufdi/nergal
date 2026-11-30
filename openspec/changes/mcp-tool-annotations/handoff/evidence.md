# Evidence: mcp-tool-annotations (FRI-631)

## Baseline (2026-11-30)

- Base: main `6f0fad2`. Main CI failed on `b3a6f3f` with a clippy `needless_range_loop` lint in `src-tauri/src/terminal/session_placeholder_tests.rs:153` that the local toolchain (rustc 1.99.0) did not report. Fixed on main in `6f0fad2` after `rustup update stable` (rustc 1.100.1), merged into this branch (`b68e916`).
- `cargo clippy --all-targets -- -D warnings` on rustc 1.100.1: exit 0. A manifest warning remains: `unused dependency pulldown-cmark` (`src-tauri/Cargo.toml:21`), pre-existing and outside this change.
- `cargo fmt --check`: exit 0. `cargo test --lib placeholder`: 37 passed, 0 failed, 2 ignored.

## Plan review

- iprev round 1 (opus): REVISE, 10 items (1 High: `send_to_session` injects a turn into another session; resolved by the user, who accepted running it without Codex approval). Round 2: APPROVED, 2 lows fixed. Reviews in `handoff/iprev/`.
