## 1. APC guard

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/apc_guard_tests.rs`, cover the spec scenarios with a small cap (for example 64 bytes): oversized APC cut with one CAN, count carried across reads split at every byte position, a body under the cap passed byte for byte, a new APC after the cut counts from zero, `ESC`, `0x00`, `_` opens an APC, and `0xa0-0xff` bytes do not count
- [ ] 1.2 Test (Red): differential test with a `VTParser` oracle whose actor records the length of every `apc_dispatch` payload. Generate every prefix of 0 to 3 bytes after `ESC` (exhaustive over the interesting bytes `0x00`, `0x17`, `0x18`, `0x1a`, `0x1b`, `0x20`, `0x5f`, `0x7f`, `0x80`, `0x9c`, `0xa0`, `0xff`, and random bytes from a fixed seed), then `_`, a body, and a tail, with a cap of 16 bytes. Assert that every payload the oracle dispatches from the guarded bytes is at most 16 bytes, and, only for inputs where no byte in `0xc2-0xf4` precedes an ESC (vtparse swallows that ESC inside a UTF-8 sequence, so the guard may open and cut an APC the oracle does not), that the guard output equals the input byte for byte whenever the oracle dispatches no payload over 16 bytes from the raw bytes. The first assertion holds unconditionally
- [ ] 1.2a Test (Red): add the cases `ESC 0xff _`, `ESC 0x7f _`, and `ESC 0xa5 _` followed by a body past the cap; assert the cut
- [ ] 1.3 Create `src-tauri/src/terminal/apc_guard.rs` with `APC_BODY_CAP` (96 MiB), `ApcGuard::new`, `ApcGuard::with_cap`, and `guard` returning `Cow<[u8]>` (borrowed when nothing changes); register it in `src-tauri/src/terminal/mod.rs`
- [ ] 1.4 Make 1.1 and 1.2 pass

## 2. Session wiring

- [ ] 2.1 Test (Red): in a session test file, feed `ESC _ X` plus 2 MiB of body into a session built with a 1 MiB cap and assert the bytes leaving the guard hold at most 1 MiB of body plus one CAN, and that a `VTParser` actor fed those bytes dispatches payloads of at most 1 MiB; then feed `ESC \` and `hello` and assert `hello` is on the grid
- [ ] 2.2 Test (Red): feed an oversized non-kitty APC and then the `a=T,U=1,i=42` kitty sequence from the existing key-reader scenario; assert one kitty action paired with a record whose `U` is `1`
- [ ] 2.3 Test (Red): feed a single-APC kitty PNG of 1 MiB and a 4096-byte chunked transfer through `advance_bytes`; assert the same kitty actions as before the change
- [ ] 2.3a Test (Red): with a session guard cap of 64 bytes (a multiple of 4, so the truncated base64 decodes), feed `ESC _ G a=T,f=100,i=9,q=0,m=1 ;` plus a base64 body past the cap, then `ESC _ G a=d ESC \`; assert the session queues no kitty reply to the PTY, and that a later `m=0` chunk is not joined to the dropped transfer
- [ ] 2.3b Test (Red): feed a cut `ESC _ G a=q,i=9,q=0,m=1 ;` plus a body past the 64-byte cap; assert the session queues no kitty reply to the PTY
- [ ] 2.4 Add an `apc_guard` field to `Session`, with a setter for the cap used by tests, and run it once in `advance_bytes` before `kitty_keys.feed` and `parser.parse_as_vec` (`session.rs:317-318`)
- [ ] 2.5 Make 2.1 to 2.3b pass

## 3. Spec

- [ ] 3.1 Confirm the delta spec in `specs/terminal-wezterm/spec.md` matches the implemented behavior; update it before archive if the cap value or the cut byte changed

## 4. Verification

- [ ] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`
- [ ] 4.2 `cd src-tauri && cargo test`
- [ ] 4.3 `cd src-tauri && cargo fmt --check`
- [ ] 4.4 `npx tsc --noEmit`
- [ ] 4.4a Edit the throughput test at `session_placeholder_tests.rs:661`: add a test-only switch on `Session` that bypasses the guard, add a branch that measures the key reader without the guard, and rename the test to name the guard and the key reader
- [ ] 4.5 `cd src-tauri && cargo test --release -- --ignored --nocapture the renamed throughput test` and compare three runs: the pipeline without the key reader, the pipeline with it, and the pipeline with the key reader and the guard; the guard run must cost at most 10 percent more than the run with the key reader only, a margin separate from the key reader's 25 percent
- [ ] 4.6 Cross-platform: confirm the new module has no OS-specific code, so `macos-cross-check` and `windows-check` stay green
- [ ] 4.7 Manual check: run `pnpm tauri dev`, open a session shell, and run `head -c 300000000 /dev/zero | tr '\0' A | (printf '\033_X'; cat)`; confirm Nergal's memory stays under about 500 MiB and the terminal still accepts input
- [ ] 4.8 Manual check: view an image with `chafa -f kitty` and with yazi in a session; confirm both still draw
