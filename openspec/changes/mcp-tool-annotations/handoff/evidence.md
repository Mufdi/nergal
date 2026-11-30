# Evidence: mcp-tool-annotations (FRI-631)

## Baseline (2026-11-30)

- Base: main `6f0fad2`. Main CI failed on `b3a6f3f` with a clippy `needless_range_loop` lint in `src-tauri/src/terminal/session_placeholder_tests.rs:153` that the local toolchain (rustc 1.99.0) did not report. Fixed on main in `6f0fad2` after `rustup update stable` (rustc 1.100.1), merged into this branch (`b68e916`).
- `cargo clippy --all-targets -- -D warnings` on rustc 1.100.1: exit 0. A manifest warning remains: `unused dependency pulldown-cmark` (`src-tauri/Cargo.toml:21`), pre-existing and outside this change.
- `cargo fmt --check`: exit 0. `cargo test --lib placeholder`: 37 passed, 0 failed, 2 ignored.

## Plan review

- iprev round 1 (opus): REVISE, 10 items (1 High: `send_to_session` injects a turn into another session; resolved by the user, who accepted running it without Codex approval). Round 2: APPROVED, 2 lows fixed. Reviews in `handoff/iprev/`.

## Group 1: tool annotations (2026-11-30)

- Red (test-writer, sonnet): `src-tauri/src/mcp/annotations_tests.rs` (tasks 1.1, 1.2) and the widened shim parity test in `src-tauri/src/mcp/shim.rs` (task 1.3, drift guard). Red run: both new tests failed on the assertion for `whoami` (`annotations` null; approval required). Shim test passed before Green, as expected. Locked in `handoff/.red-tests`; committed in `6cc6867`.
- Green (Builder, sonnet): 15 `annotations` lines added to `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, nothing else changed. No deviations, no locked-test conflicts.
- Locks re-hashed after Green: unchanged (`ae87072` annotations_tests.rs, `e8f8669` shim.rs).

### Gates (rustc 1.100.1)

| Gate | Result | Detail |
|------|--------|--------|
| 1. `cargo clippy --all-targets -- -D warnings` | PASS | exit 0 (pre-existing manifest warning: unused `pulldown-cmark`) |
| 1. `npx tsc --noEmit` | PASS | exit 0 |
| 2. `cargo test` | PASS | exit 0; lib `1628 passed; 0 failed; 5 ignored`; other suites green |
| 3. `cargo fmt --check` | PASS | exit 0 |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 2. Red locks | PASS | 2 locked file(s) unchanged |
