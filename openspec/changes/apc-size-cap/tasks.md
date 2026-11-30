## 1. APC guard

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/apc_guard_tests.rs`, cover the spec scenarios with a small cap (for example 64 bytes): oversized APC cut with one CAN, count carried across reads split at every byte position, a body under the cap passed byte for byte, a new APC after the cut counts from zero, `ESC`, `0x00`, `_` opens an APC, and `0xa0-0xff` bytes do not count
- [ ] 1.2 Test (Red): feed guarded and raw bytes to a real `VTParser` and assert the dispatched APC data is identical below the cap and at most the cap bytes above it
- [ ] 1.3 Create `src-tauri/src/terminal/apc_guard.rs` with `APC_BODY_CAP` (96 MiB), `ApcGuard::new`, `ApcGuard::with_cap`, and `guard` returning `Cow<[u8]>` (borrowed when nothing changes); register it in `src-tauri/src/terminal/mod.rs`
- [ ] 1.4 Make 1.1 and 1.2 pass

## 2. Session wiring

- [ ] 2.1 Test (Red): in a session test file, feed `ESC _ X` plus 2 MiB of body into a session built with a 1 MiB cap and assert both parsers hold at most 1 MiB; then feed `ESC \` and `hello` and assert `hello` is on the grid
- [ ] 2.2 Test (Red): feed an oversized non-kitty APC and then the `a=T,U=1,i=42` kitty sequence from the existing key-reader scenario; assert one kitty action paired with a record whose `U` is `1`
- [ ] 2.3 Test (Red): feed a single-APC kitty PNG of 1 MiB and a 4096-byte chunked transfer through `advance_bytes`; assert the same kitty actions as before the change
- [ ] 2.4 Add an `apc_guard` field to `Session`, with a setter for the cap used by tests, and run it once in `advance_bytes` before `kitty_keys.feed` and `parser.parse_as_vec` (`session.rs:317-318`)
- [ ] 2.5 Make 2.1 to 2.3 pass

## 3. Spec

- [ ] 3.1 Confirm the delta spec in `specs/terminal-wezterm/spec.md` matches the implemented behavior; update it before archive if the cap value or the cut byte changed

## 4. Verification

- [ ] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [ ] 4.2 `cd src-tauri && cargo test`
- [ ] 4.3 `cd src-tauri && cargo fmt --check`
- [ ] 4.4 `npx tsc --noEmit`
- [ ] 4.5 `cd src-tauri && cargo test --release -- --ignored --nocapture advance_bytes_over_64_mib` and confirm the cost stays within the existing 25 percent budget
- [ ] 4.6 Cross-platform: confirm the new module has no OS-specific code, so `macos-cross-check` and `windows-check` stay green
- [ ] 4.7 Manual check: run `pnpm tauri dev`, open a session shell, and run `head -c 300000000 /dev/zero | tr '\0' A | (printf '\033_X'; cat)`; confirm Nergal's memory stays under about 500 MiB and the terminal still accepts input
- [ ] 4.8 Manual check: view an image with `chafa -f kitty` and with yazi in a session; confirm both still draw
