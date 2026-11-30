## Verified codebase facts (do not re-assume)

- `vtparse` 0.6.2 comes from the wezterm git tag `20240203-110809-5046fc22` (`src-tauri/Cargo.lock:6953-6955`). Both termwiz and Nergal's key reader use this one revision.
- `apc_data` is a `Vec<u8>` field of the parser (`vtparse/src/lib.rs:345`). `ApcStart` clears it, `ApcPut` pushes one byte, `ApcEnd` dispatches `mem::take` of it (`vtparse/src/lib.rs:593-601`). Nothing limits its size.
- The `apc_string` transition table (`vtparse/src/transitions.rs:281-290`) keeps `0x00-0x17`, `0x19`, `0x1c-0x1f`, `0x20-0x7f`. Everything else goes through `anywhere_or` (`transitions.rs:26-42`).
- `anywhere_or` leaves the state on `0x18` and `0x1a` (ground), `0x1b` (escape), `0x80-0x9f` (various), and ignores `0xa0-0xff` by staying in the state.
- The `escape` table (`transitions.rs:68-91`): `0x00-0x17`, `0x19`, `0x1c-0x1f` execute and stay; `0x7f` is ignored and stays; `0x20-0x2f` go to escape-intermediate; `0x30-0x4f`, `0x51-0x57`, `0x59`, `0x5a`, `0x5c`, `0x60-0x7e` dispatch to ground; `0x5b`, `0x5d`, `0x50`, `0x58`, `0x5e` go to CSI, OSC, DCS, SosPm; `0x5f` goes to APC; the rest falls to `anywhere_or(i, Escape)`, so `0x18`, `0x1a`, `0x80-0x9f` leave, ESC stays, and `0xa0-0xff` stay.
- `KittyImage::parse_apc` runs in the key reader (`kitty_apc.rs:66`) and in termwiz's `apc_dispatch` (`termwiz/src/escape/parser/mod.rs:217`).
- `check_transmit` rejects direct PNG data (`kitty_gate.rs:735`). Tests that need an open transfer use raw RGBA (`f=32,s=..,v=..`) or RGB.
- The gate holds one open chunked transfer in `self.transfer` (`kitty_gate.rs:190`); a kitty action that is not a continuation takes it (`kitty_gate.rs:349`); non-kitty APCs never reach the gate (`parser/mod.rs:217-220`); queries are not answered while `more_data_follows` (`kitty_gate.rs:431`).
- The exit action of `ApcString` is `ApcEnd` (`transitions.rs:346`), so any leaving byte dispatches the data collected so far. BEL is kept as data and does not end an APC.
- The escape state moves to `ApcString` on `0x5f` (`transitions.rs:88`) and stays in escape on C0 controls (`transitions.rs:72-74`).
- `Session::advance_bytes` is at `src-tauri/src/terminal/session.rs:300`. It feeds `self.kitty_keys.feed(bytes)` and `self.parser.parse_as_vec(bytes)` from the same slice (`session.rs:317-318`). The comment at `session.rs:315` already states both must see the same bytes.
- `KittyKeyReader::feed` calls `self.parser.parse(bytes, &mut self.actor)` and collects payloads in `ApcCollector::apc_dispatch` (`src-tauri/src/terminal/kitty_apc.rs:30-32`, `kitty_apc.rs:59`).
- The kitty gate caps one PNG transmission at `MAX_PNG_BYTES = 64 * 1024 * 1024` (`src-tauri/src/terminal/kitty_gate.rs:30`). Its lifetime caps are `max_bytes` 256 MiB and `max_virtual_bytes` 256 MiB (`kitty_gate.rs:46-58`).
- `ProgramStatusScanner` is a byte-level state machine that carries state across reads (`src-tauri/src/terminal/program_status.rs:15-60`). It is the model for the new guard.
- Terminal submodules are declared in `src-tauri/src/terminal/mod.rs` (`kitty_apc` at line 17, `program_status` at line 21).
- The throughput record test is `advance_bytes_over_64_mib_costs_at_most_a_quarter_more_than_the_pipeline_without_the_key_reader` in `src-tauri/src/terminal/session_placeholder_tests.rs:661` (ignored, run with `--release -- --ignored`).

## Plan

1. **Guard module.** Add `src-tauri/src/terminal/apc_guard.rs` and register it in `mod.rs` as `pub(crate) mod apc_guard;`. Tests live in `apc_guard_tests.rs`, wired with `#[path]` as `kitty_apc.rs` does.
   - `pub(crate) const APC_BODY_CAP: usize = 96 * 1024 * 1024;`
   - `ApcGuard::new()` and `ApcGuard::with_cap(cap)`. The second is `pub(crate)` and lets tests use a small cap. `Session` gets a `#[cfg(test)]` setter that swaps in a guard with a small cap.
   - `fn guard<'a>(&mut self, bytes: &'a [u8]) -> Cow<'a, [u8]>`. It returns `Cow::Borrowed` until the first byte it must change, then copies the prefix and continues into an owned buffer.
   - State: `Ground`, `Esc`, `InApc { kept: usize }`, `Dropping`.
   - Transitions follow the diagram in `design.md`. In `Esc`, the bytes `0x00-0x17`, `0x19`, `0x1c-0x1f`, `0x7f`, `0xa0-0xff`, and ESC keep the state. `_` goes to `InApc`. CAN, SUB, `0x80-0x9f`, and `0x20-0x7e` except `_` go to `Ground`. The byte `0x7f` is ignored in `Esc` and counted in `InApc`; the two tables differ on purpose.
   - In `Ground`, ESC goes to `Esc`. Every other byte stays.
   - In `InApc`, a kept byte increments `kept`. When `kept` would pass the cap, emit CAN and go to `Dropping`. ESC goes to `Esc`. CAN, SUB, and `0x80-0x9f` go to `Ground`. `0xa0-0xff` pass and do not count.
   - In `Dropping`, kept bytes and `0xa0-0xff` are skipped. ESC, CAN, SUB, and `0x80-0x9f` are forwarded and move the state as in `InApc`.
2. **Wire it in.** Add an `apc_guard: ApcGuard` field to `Session`, built in the constructor near `kitty_keys` (`session.rs:223`). In `advance_bytes`, call it once after `status_scanner` and use the result for `self.kitty_keys.feed` and `self.parser.parse_as_vec` (`session.rs:317-318`). The scanner and `track_sync_mode` keep the raw bytes.
3. **Specs.** The delta spec in this change becomes the main spec entry at archive time.

## Edge cases

- The cap lands exactly on the last body byte before ESC. Count is cap, not over, so nothing is cut.
- A read ends right after the CAN. State `Dropping` carries to the next read.
- ESC arrives inside `Dropping`. State goes to `Esc`, ESC is forwarded, and `\` follows as a harmless ground escape.
- An APC starts inside an OSC or DCS string. The parser leaves the string on ESC, and so does the guard.
- Truncated dispatch: the parser dispatches the first cap bytes at CAN. The kitty parse of that data fails or the gate budgets reject it. Both parsers get the same bytes, so pairing is unchanged.
- A cut kitty APC with `m=1`: the gate holds a transfer only if the truncated base64 decodes, so the test cap equals the header length plus a multiple of 4. The transfer test uses `Ga=t,f=32,s=100,v=100,i=9,q=0,m=1;` (34 bytes) with a cap of 74. It never replies. The next kitty action that is not a continuation, such as `a=d`, discards it. A cut `a=q,m=1` also gets no reply. Session tests cover both.
- ESC swallowed by the parser's UTF-8 sequence state: the guard may open an APC the parser does not. The guard then cuts only after 96 MiB with no terminator, and drops bytes the parser would print. This needs invalid UTF-8 immediately before `ESC _` and a 96 MiB body, so it does not occur in realistic programs.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| Guard module | State table differs from `vtparse` | Tests encode the verified table; byte-by-byte equivalence test against a real `VTParser` fed guarded and raw bytes below the cap |
| Wiring | Throughput drops | Borrowed `Cow` on the unchanged path; the guard has its own 10 percent margin over the pipeline before this change, separate from the key reader's 25 percent |
| Wiring | Key reader and termwiz diverge | Both read the one guarded slice; the alignment scenario is a session test |
