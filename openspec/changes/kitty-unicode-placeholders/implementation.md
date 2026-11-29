# Implementation Plan: kitty-unicode-placeholders

> Grounded in branch `mufdidev/fri-624-kitty-placeholders` at `e999968`, symbols verified 2026-11-26. `WZ` = `~/.cargo/git/checkouts/wezterm-26cdb9e734a97642/5046fc2`. `CC` = `~/.local/share/claude/versions/2.1.332` (byte offsets). Behaviour, not only symbol existence, verified for the facts below.

## Verified codebase facts (do not re-assume)

Nergal:
- `TerminalSession` fields (`src-tauri/src/terminal/session.rs:111-139`): `pixel_width`/`pixel_height` `:115-116` (already clamped to at least one pixel per cell by `clamp_pixel_geometry` `:86-104`), `image_registry` `:133`, `status_reply: Option<Box<dyn Write + Send>>` `:135`, `parser: termwiz::escape::parser::Parser` `:137`, `kitty_gate: KittyGate` `:138`. Built in `with_config_and_pixels` `:176-219`.
- `advance_bytes` (`session.rs:284-306`): `track_sync_mode`, then the OSC 7501 scanner writes its reply to `status_reply` before parsing (`:287-299`), then `parser.parse_as_vec(bytes)` `:300`, `kitty_gate.admit(actions, cols, rows)` `:301-303`, `perform_capping_stacks(actions)` `:304`.
- `perform_capping_stacks` (`session.rs:310-325`) batches actions and, at each action with a placement footprint (`placement_footprint` `:32-45`: `Display` or `TransmitDataAndDisplay` with `c` and `r`), first applies the batch, then drops the placement when `stack_is_full` (`:327-357`) and calls `kitty_gate.mark_capped()`.
- `grid_snapshot` (`session.rs:615-722`): walks `line.visible_cells()` per visible line (`:649-688`); images come from `attrs.images()` (`:655-670`), each registered with `image_registry.insert(data)` and hashed once per `Arc` pointer through `hex_by_image` (`:647`, `:658-661`); `CellSnapshot.ch = cell.str().to_owned()` `:672`; `fg` from `color_to_rgba(attrs.foreground(), ..)` `:673`. Runs merge through `OpenRuns`/`MergeKey` (`:745-779`) in `push_image_cell_hashed` (`:781-837`), which takes a `termwiz::image::ImageCell`.
- `KittyGate` (`src-tauri/src/terminal/kitty_gate.rs`): `admit(&mut self, actions: Vec<Action>, cols, rows) -> Vec<Action>` `:119-142` sets `swallow_terminator` when a kitty action is not forwarded and drops the next `Esc(StringTerminator)` `:130-134`; disabled gate drops all kitty actions `:145-147`; a continuation is tried first `:148-152`; `judge` `:156-194` drops `Query` `:190-192`; `judge_delete` `:196-222` (only `All`, `ByImageId`, placement id stripped); `judge_transmit` `:224-260`; `Transfer { transmit, placement, expected_len, collected, charge }` `:64-70`; `forward` `:285-311`; `check_transmit` `:313-342` (direct only, no compression, no image number, RGB 3 or RGBA/None 4 bytes per pixel, 1..=max_side, charge `max(w*h*4, 4096)`); `fits`/`try_charge` `:344-364`; `mark_capped`/`trip` `:366-385`; `continuation` `:390-404` checks only transmit fields, so a `q=2` continuation is accepted; `placement_cells` `:413-426`; `decode_chunk` `:430-436`. Gate tests call `gate.admit(parsed(bytes), COLS, ROWS)` (`kitty_gate_tests.rs:60-62`) and assert `a=q` is dropped (`:451`).
- The production session is built once, in `build_terminal_session` (`src-tauri/src/pty.rs:148-166`): one `PtyWriteQueue`; wezterm's writer and `set_status_reply` are both `queue.writer()` (`:155-164`). The reader thread calls `advance_bytes` then `take_kitty_capped_notice` and emits `terminal:kitty-capped` (`pty.rs:890-914`). `terminal_image` reads `image_registry().get(hash)` under the session lock and decodes after the lock (`pty.rs:2562-2595`).
- `PtyWriteQueue` (`src-tauri/src/terminal/write_queue.rs:13-50`): an mpsc channel; bytes reach the PTY in send order.
- `ImageRegistry` holds `Weak<ImageData>` (`src-tauri/src/terminal/image_fetch.rs:60-82`). `payload_for` (`:118-145`) tells the two kinds apart by the `ImageDataType` variant: `Rgba8` is served as kind 0 with its stored size (`:120-125`); `EncodedFile(bytes)` whose magic is PNG, JPEG or GIF (`is_allowed_encoding` `:190-195`, PNG = `\x89PNG\r\n\x1a\n`) is served undecoded as kind 1 with the size from `data.dimensions()` (`:126-130`); TIFF, BMP and WebP are decoded to kind 0 (`:132-144`); anything else is `UnsupportedFormat`. This is the FRI-611 path iTerm2 PNGs take, so a virtual PNG stored as `EncodedFile` needs no change to `image_fetch.rs` or the frontend.
- `KittyGate::with_limits` reads `NERGAL_DISABLE_KITTY` once, when the gate is built (`kitty_gate.rs:22`, `:94-97`); `with_limits_and_switch(limits, disabled)` takes it as a parameter for tests (`:99-109`). `trip()` clears any in-flight transfer (`:376`).
- `KittyGate::check_transmit` returns `None` for `KittyImageFormat::Png` (`kitty_gate.rs:326`): emulator-bound PNG stays dropped. The lifetime totals live in `Totals` (`kitty_gate.rs:47-54`); `totals.transmissions > 0` means the emulator has received a kitty transmission.
- `ImageRun` (`src-tauri/src/terminal/types.rs:88-103`): `hash, col, span, u0, v0, u1, v1, pad_left, pad_top, pad_right, pad_bottom, z`. Frontend `runRects` (`src/components/terminal/imagePlacement.ts:16-43`) draws the `u`/`v` slice into `span * cellW - padLeft - padRight` by `cellH - padTop - padBottom`; `paintRow` layers (`src/components/terminal/terminalService.ts:1436-1492`) need no change.
- `src-tauri/Cargo.toml:84-85` pins `wezterm-term` and `termwiz` to tag `20240203-110809-5046fc22`; `Cargo.lock:6952-6954` already holds `vtparse 0.6.2` from that tag (termwiz depends on it, `WZ/termwiz/Cargo.toml:44`).
- `docs/architecture.md:67` describes the terminal pipeline (parser, gate, write queue).

wezterm/termwiz:
- termwiz's `Parser` wraps `vtparse::VTParser` (`WZ/termwiz/src/escape/parser/mod.rs:11`, `:59-62`) and bypasses it in tmux control mode (`:86-115`, entered at `:246-250`). Its `apc_dispatch` emits `Action::KittyImage` only when `KittyImage::parse_apc` accepts the data (`:216-222`).
- `KittyImage` derives `Debug, Clone, PartialEq, Eq` (`WZ/termwiz/src/escape/apc.rs:1011`). `parse_apc` (`:1064-1121`): keys after `G` up to the first `;`, split on `,`, stored in a `BTreeMap` (last duplicate wins), a key without `=` rejects the APC; unknown keys (`U`, `e`, `P`, `Q`) are ignored; `a` defaults to `t`. `Query { transmit }` has no verbosity (`:1088-1090`). Verbosity accepts only `q` absent, `0`, `1`, `2` (`:447-454`). Placement keys `:618-636`; delete keys `:722-765` (`d` defaults to `a`).
- `vtparse::VTActor` has 9 required methods, no defaults (`WZ/vtparse/src/lib.rs:81-174`). APC data is collected without a bound (`:345`, `:593-601`) and handed over with `apc_dispatch(Vec<u8>)`.
- `Terminal::perform_actions` builds a new `Performer` per call (`WZ/term/src/terminal.rs:164-173`); `Performer` flushes printed text on drop (`WZ/term/src/terminalstate/performer.rs:50-54`) and drops a zero-width grapheme that starts a flush (`:132-143`). Combining marks printed in the same call join the base character's cell.
- `U+10EEEE` is private use, width 1 (`WZ/termwiz/src/widechar_width.rs:1533`); NFC normalization is off by default (`WZ/term/src/config.rs:199-201`).
- wezterm writes replies through `BufWriter<ThreadedWriter>`, a thread per terminal (`WZ/term/src/terminalstate/mod.rs:448-478`, `:509`).
- `CSI 16 t` answers `pixel_width / cols` by `pixel_height / rows`, integer division (`WZ/term/src/terminalstate/mod.rs:2029-2039`).
- `ImageDataType::new_single_frame(width, height, data)` asserts `width * height * 4 == data.len()` (`WZ/termwiz/src/image.rs:269-285`); `ImageDataType::EncodedFile(Vec<u8>)` (`:202`); `ImageData::with_data` hashes the bytes with SHA-256 through `compute_hash` (`:304-310`, `:545-551`); `hash()` `:567`; `dimensions()` reads only the header of an encoded file (`image::io::Reader::into_dimensions`, `:343-359`). wezterm converts RGB to RGBA before storing (`WZ/term/src/terminalstate/kitty.rs:789-799`).
- wezterm's kitty deletes touch only kitty placements: `All` calls `kitty_remove_all_placements` (`WZ/term/src/terminalstate/kitty.rs:265-268`), `ByImageId` removes by kitty id (`:241-264`). A delete skipped before any kitty transmission reached wezterm changes nothing there; sixel and iTerm2 images are not kitty placements.
- `CellAttributes::foreground()` (`WZ/termwiz/src/cell.rs:333`) and `underline_color()` (`:529`) return `ColorAttribute`.

Claude Code 2.1.332 and yazi 26.1.22 (binaries, read 2026-11-26):
- CC `352061900-352063200`: placeholder color `38;5;<id>` below a small-id limit, else `38;2;R;G;B`; each cell is `U+10EEEE` + row diacritic + column diacritic; `columns`, `rows` asserted at most 297; transmit `a=T,U=1,q=2,f=<100|32|24>[,s=W,v=H],i=<id>,c=<cols>,r=<rows>`; chunked as `<head>,m=1;<b64>`, then `m=1,q=2;<b64>` … `m=0,q=2;<b64>`; delete `a=d,d=I,i=<id>,q=2`; probe `i=31,s=1,v=1,a=q,t=d,f=24;AAAA`; file probe `i=31,s=1,v=1,a=q,t=f,f=32;<b64 path>`.
- CC `333310643`: a mod `Image` source is `{ png }`, `{ rgba, width, height }`, `{ file, format }` or `{ shm, … }`.
- yazi: transmit `q=2,a=T,C=1,U=1,f=..,s=..,v=..,i=..,m=..` (no `c`, `r`); delete `q=2,a=d,d=A`; probe identical to CC's; it queries `CSI 16 t`.

## Execution order

1. `src-tauri/Cargo.toml`: `vtparse` git dependency at the same tag.
2. `terminal/kitty_apc.rs` (key reader and pairing), pure, with tests.
3. `terminal/kitty_placeholder.rs` (diacritic table, cell parsing, inference, tile math), pure, with tests.
4. `terminal/kitty_virtual.rs` (store), pure, with tests.
5. `terminal/kitty_gate.rs`: keyed entry point, virtual operations, query reply; `admit` becomes a wrapper.
6. `terminal/session.rs`: own the reader and the store; `advance_bytes` pairs and applies items; `grid_snapshot` resolves placeholders.
7. `terminal/mod.rs` module declarations; `docs/architecture.md:67`.

## Plan

### 1. Dependency (`src-tauri/Cargo.toml`)

- Add `vtparse = { git = "https://github.com/wezterm/wezterm.git", tag = "20240203-110809-5046fc22" }` next to `termwiz` (`:85`). `cargo tree -i vtparse` must show one `vtparse` package.

### 2. Key reader (`terminal/kitty_apc.rs`)

- `KittyKeys { unicode_placeholder: bool, reply_allowed: bool }`, `Default` both false, which is also what an unpaired action gets. From a paired record: `unicode_placeholder` is `U` equal to `1`; `reply_allowed` is `q` absent or `0`. Because the default forbids replies, a mismatch, a missing record and the `admit` wrapper can never produce a reply (review round 1, finding 2).
- `KittyRecord { image: KittyImage, keys: KittyKeys }`.
- `KittyKeyReader` owns a `vtparse::VTParser` and an actor whose `apc_dispatch` pushes the data; the other eight `VTActor` methods do nothing. `feed(&mut self, bytes) -> VecDeque<KittyRecord>`: parse, then for each payload keep it only if `KittyImage::parse_apc(&payload)` returns `Some(image)`, and read `U` and `q` from the keys part with the same split rules as `parse_apc` (bytes after `G` up to the first `;`, `,`-separated `k=v`, last duplicate wins).
- `pair(actions: Vec<Action>, records: VecDeque<KittyRecord>) -> Vec<(Action, KittyKeys)>`: non-kitty actions get default keys; each `Action::KittyImage(image)` pops the front record and uses its keys only when `record.image == *image`; on the first mismatch, log once (`tracing::warn!`) and give default keys to that action and every later one; leftover records are dropped with the same log.

### 3. Placeholder resolver (`terminal/kitty_placeholder.rs`)

- `ROW_COLUMN_DIACRITICS`: the 297 code points of the appendix, in order; index = value. Lookup by binary search.
- `parse_cell(text) -> Option<Parsed>`: `None` when the text does not start with `U+10EEEE`; otherwise `Parsed::Malformed` or `Parsed::Placeholder { row, col, msb }` (each `Option`, `msb <= 255`).
- `PlaceholderCell { col: usize, parsed, fg: ColorAttribute, underline: ColorAttribute }` for one line, left to right. `resolve_line(cells, lookup, cell_w, cell_h) -> Vec<Tile>` applies kitty's three inference rules against the placeholder cell directly to the left (same terminal column minus one), defaults missing values to 0, computes the id (`PaletteIndex(n)` → `n`; true color → `R << 16 | G << 8 | B` after converting the `SrgbaTuple` back to bytes with `round`; default → none; `| msb << 24`), looks the id up (`lookup: impl Fn(u32) -> Option<(Arc<ImageData>, width, height, columns, rows)>`), and computes the cell's tile.
- Tile math (all `f32`, cell size from `pixel_width / cols` and `pixel_height / rows` as integers, matching `CSI 16 t`): box = `columns * cw` by `rows * ch`; `scale = min(box_w / w, box_h / h)`; fitted size `w * scale` by `h * scale`, offset `(box - fitted) / 2`; the cell's rectangle intersected with the fitted rectangle gives `u0, u1, v0, v1` (fractions of the fitted size) and the paddings (rounded to `u16`); empty intersection, `row >= rows` or `col >= columns` gives no tile.
- Merge: consecutive tiles of the same image whose terminal columns are adjacent, with equal `v0, v1, pad_top, pad_bottom`, where the previous tile's `u1` equals the next tile's `u0` and the previous tile has `pad_right` 0 and the next `pad_left` 0, extend one `ImageRun` (`span += 1`, take the new `u1` and `pad_right`). z is 0.

### 4. Store (`terminal/kitty_virtual.rs`)

- `VirtualImage { data: Arc<ImageData>, width, height, columns, rows }`; `VirtualImages { images: HashMap<u32, VirtualImage> }` with `apply(op)`, `get(id)`, `len()`.
- `VirtualPixels::{Raw { bytes_per_pixel, bytes }, Png(Vec<u8>)}`.
- `VirtualOp::Store { image_id, width, height, pixels: VirtualPixels, columns, rows }`: `Raw` is expanded from RGB to RGBA when needed, then `ImageData::with_data(ImageDataType::new_single_frame(..))` (the gate guarantees the exact length, so the assert holds); `Png` becomes `ImageData::with_data(ImageDataType::EncodedFile(bytes))` with `width`/`height` from `IHDR`. `Place { image_id, columns, rows }`, `Remove(image_id)`, `Clear`. The gate only emits `Place` and `Remove` for ids its ledger holds.

### 5. Gate (`terminal/kitty_gate.rs`)

- `GateGeometry { cols, rows, cell_width, cell_height }`; `GateItem::{Emulator(Action), Virtual(VirtualOp), Reply(Vec<u8>)}`.
- `admit_keyed(&mut self, actions: Vec<(Action, KittyKeys)>, geometry) -> Vec<GateItem>`. `admit(actions, cols, rows)` keeps its signature: default keys, a geometry with cell size 1, and only the `Emulator` items, so FRI-613 tests are unchanged.
- In `admit_keyed`, a kitty action that yields no `Emulator` item sets `swallow_terminator` exactly as a dropped action does today.
- Live budget (design D7): `VirtualLedger { charged: HashMap<u32, u64>, live_bytes: u64 }` in the gate, with limits `max_virtual_bytes` (256 MiB) and `max_virtual_images` (1024) as new `GateLimits` fields in `Default` (`kitty_gate.rs:34-45`). Every `GateLimits { .. }` literal in the locked tests ends with `..limits()` or `..GateLimits::default()` (`kitty_gate_tests.rs:876-1385`, `session_kitty_tests.rs:465`, `:749`, checked 2026-11-26), so new fields keep them compiling. Charge = `max(w * h * 4, stored_len, 4096)`. Fit check for id N: `live_bytes - charged[N] + charge <= max_virtual_bytes` and the entry count after insert `<= max_virtual_images`. On success: update the ledger, emit `Virtual(Store)`. On failure: emit nothing, keep the old entry, `tracing::warn!` once until the next accepted virtual transmission; never `trip()`.
- The lifetime `capped` flag and `Totals` are not consulted or changed by virtual transmissions or `a=p,U=1`. `disabled` still drops everything.
- `TransmitDataAndDisplay` with `unicode_placeholder`: `check_virtual_transmit` = `check_transmit`'s rules for raw formats, or for `Png`: direct data, no compression, no image number, expected length unknown (collected bytes capped at 64 MiB per transfer); `image_id >= 1`; `virtual_box(placement, size, geometry)` (explicit `c` and `r` in 1..=297, or both absent → `ceil(width / cw)`, `ceil(height / ch)` in 1..=297, with the size from `s`/`v` or, for PNG, from `IHDR` after assembly; `x`, `y` absent or 0; `w`, `h` absent). The in-flight `Transfer` gains a destination (emulator placement or virtual box) and an optional expected length, so chunks assemble once for both. On the final chunk, a PNG passes `png_size(bytes)`: the 8-byte signature, then a chunk with length 13 and type `IHDR`, then big-endian width and height each in 1..=4096; otherwise drop. `png_size` reads every field with `bytes.get(range)` and returns `None` on a short slice, never indexing directly (review round 1, finding 3); it does not check the CRC. Then the budget check, then `Virtual(Store)`.
- `Display` with `unicode_placeholder`: `image_id >= 1`, no image number, explicit `c` and `r` in 1..=297, id held by the ledger; yields `Virtual(Place)` with no charge (one image is one virtual placement).
- `TransmitData` ignores `unicode_placeholder`.
- Deletes: a valid `All` yields `Virtual(Clear)` and empties the ledger; a valid `ByImageId` for a held id yields `Virtual(Remove(id))` and refunds it. The emulator part (`Emulator(delete)`, counted toward `max_deletes`): for `ByImageId`, only when `totals.transmissions > 0`; for `All`, only when a new flag `emulator_touched` is set. `emulator_touched` is set whenever an `Emulator` transmission or placement is emitted and cleared when an `All` delete is emitted to the emulator. A delete that is not emitted to the emulator does not count. Past `max_deletes` the emulator part follows FRI-613 (dropped, `trip()`), and the virtual part still applies.
- `trip()` clears the in-flight transfer only when its destination is the emulator; a virtual transfer survives (review round 1, finding 4). `mark_capped()` keeps calling `trip()`.
- Reply switch: `const QUERY_ENV: &str = "NERGAL_KITTY_QUERY"`; `with_limits` reads it once next to `DISABLE_ENV`, and the value `0` turns answers off. Add `with_switches(limits, disabled, answer_queries)`; `with_limits_and_switch(limits, disabled)` calls it with answers on, so FRI-613 tests are unchanged.
- `Query { transmit }`: yields `Reply(format!("\x1b_Gi={id};OK\x1b\\"))` only when not disabled, `answer_queries`, `keys.reply_allowed`, `image_id >= 1`, `!more_data_follows`, `check_transmit` passes (so PNG is not answered) and the direct data decodes (`decode_chunk`) to exactly `expected_len` bytes. A capped gate still answers. No charge. It still drops an in-flight transfer, as any non-continuation kitty action does.

### 6. Session (`session.rs`)

- Fields `kitty_keys: KittyKeyReader`, `virtual_images: VirtualImages`; `pub(crate) fn virtual_images(&self) -> &VirtualImages` for tests; `set_kitty_query_answers(bool)` (forwarding to `KittyGate::set_answer_queries`), next to `set_kitty_limits` (`session.rs:221-223`), so session tests switch the answer off without touching the process environment, which tests share.
- `advance_bytes`: after the OSC 7501 block, `records = kitty_keys.feed(bytes)`, `actions = parser.parse_as_vec(bytes)`, `keyed = pair(actions, records)`, `items = kitty_gate.admit_keyed(keyed, geometry)`; replace `perform_capping_stacks` with `apply_items(items)`: `Emulator` actions batch and keep the stack check; `Virtual` ops go to `virtual_images.apply` at once; `Reply` applies the current batch with `perform_actions`, then writes to `status_reply` (log a write error like the 7501 path).
- `grid_snapshot`: per line, collect `PlaceholderCell`s while walking `visible_cells`, set their `CellSnapshot.ch` to `" "`, then `resolve_line` with a lookup into `virtual_images`; register each drawn image in `image_registry` and hash it through `hex_by_image`; append the runs to the line's `runs`.

### 7. Wiring and docs

- `terminal/mod.rs`: `mod kitty_apc; mod kitty_placeholder; mod kitty_virtual;` (crate-private) and the test modules.
- `docs/architecture.md:67`: one sentence on the key reader, the virtual image store, placeholder resolution and the kitty query answer through the write queue.

## Builder coordination

- One Rust group. No frontend change: placeholder tiles are ordinary `ImageRun`s.
- Shared files: `kitty_gate.rs` and `session.rs` are edited by one Builder in order (gate first, then session); `kitty_apc.rs`, `kitty_placeholder.rs`, `kitty_virtual.rs` are new and independent.
- Test files (new, attached with `#[path]`): `kitty_apc_tests.rs`, `kitty_placeholder_tests.rs`, `kitty_virtual_tests.rs`, `kitty_gate_keyed_tests.rs` (second test module in `kitty_gate.rs`), `session_placeholder_tests.rs` (in `session.rs`). Locked FRI-613 tests stay untouched and must still pass.
- Interface for the test-writer: `KittyKeyReader::{new, feed}`, `pair`, `KittyKeys { unicode_placeholder, reply_allowed }`, `KittyRecord`; `KittyGate::admit_keyed(Vec<(Action, KittyKeys)>, GateGeometry) -> Vec<GateItem>`, `KittyGate::with_switches(limits, disabled, answer_queries)`, `KittyGate::set_answer_queries(bool)`, `TerminalSession::set_kitty_query_answers(bool)`, `GateItem::{Emulator, Virtual, Reply}`, `VirtualOp::{Store, Place, Remove, Clear}`, `VirtualPixels::{Raw, Png}`; `GateLimits { max_virtual_bytes, max_virtual_images, .. }`; `KittyGate::virtual_live_bytes()` for tests; `VirtualImages::{apply, get, len}`, `VirtualImage { width, height, columns, rows, .. }`; `kitty_placeholder::{ROW_COLUMN_DIACRITICS, parse_cell, resolve_line}`; `TerminalSession::virtual_images()`. Session tests that check replies pass one `CapturedWriter` both as the constructor writer and to `set_status_reply`, as production does.
- PNG fixtures: encode them in the test with the `image` crate (`image = "0.24"`, default features include PNG, `src-tauri/Cargo.toml:15`), e.g. `DynamicImage::new_rgba8(20, 40)` written as `ImageFormat::Png`; corrupt variants patch the signature or the `IHDR` bytes (width at offset 16, height at 20, big-endian). `image_fetch_tests.rs:30-34` holds a ready 64x48 PNG fixture.
- Trap: never feed the emulator's own parser; `Terminal::advance_bytes` stays disallowed by `src-tauri/clippy.toml`.
- Trap: the key reader must see exactly the bytes termwiz sees, in the same call, before pairing; feeding it a different slice breaks alignment silently (the fallback hides it, so test alignment directly).
- Trap: a virtual or reply-only kitty action must still swallow its trailing `ESC \`, or a stray ST reaches the emulator.
- Trap: rustfmt-clean locked test files before hashing; `rustfmt --edition 2024 --config skip_children=true` on production files.

## Per-phase risk

- [Phase 2: alignment drifts on split reads] → a test feeds the CC chunked transmission, a non-kitty APC and an APC that `parse_apc` rejects, split at every byte position, and asserts the records pair with every kitty action.
- [Phase 3: inference or tile math off by one] → tests use the kitty docs' examples (2x2 with both diacritics, 2x3 with row diacritics only, the high-byte example `33554474`) and the centered 25x30 case with exact expected fractions and paddings.
- [Phase 5: a virtual path bypasses a limit] → keyed gate tests with small injected `GateLimits` for the live byte and image limits, and the seeded fuzz loop of FRI-613 extended with `U=1` keys, asserting totals stay under caps and every `Emulator` kitty item satisfies the FRI-613 allowlist and no `Emulator` kitty item comes from an action paired with `U=1`.
- [Phase 5: a reply leaks for an unsafe query] → tests for `t=f`, `t=t`, `t=s`, `q=1`, `q=2`, no `i`, `f=100`, wrong size, `m=1`, unpaired keys (default `KittyKeys`), `answer_queries` off and a disabled gate expect no `Reply`; a capped gate expects the `Reply`.
- [Phase 5/6: slow tests in debug] → budget and loop tests inject small limits (`max_virtual_bytes` 1 MiB, `max_virtual_images` 4, 100x100 or 256x256 images); the one default-limits case ("The default budget holds 256 MiB and 1024 images") is `#[ignore]` and runs with `cargo test --release -- --ignored`.
- [Phase 5: the live ledger drifts from the store] → the gate is the only source of store operations; a seeded property test applies random virtual transmissions, replacements, `a=p,U=1` and deletes through `admit_keyed` and `VirtualImages::apply` and asserts after every step that the ledger's ids equal the store's ids, `live_bytes` equals the sum of charges, and `live_bytes <= 256 MiB` and the count `<= 1024`.
- [Phase 5: a lying PNG grows memory] → the charge includes the stored length, the transfer stops at 64 MiB, and `IHDR` is checked before the store sees the bytes; tests cover a bad signature, a first chunk other than `IHDR`, width 4097, height 0, and a valid 1x1 PNG padded to 1 MiB with an ancillary chunk (charged 1 MiB).
- [Phase 6: reply order] → a session test writes the CC probe and `ESC [ c` in one read with one captured writer for both paths and asserts the OK precedes the DA1 answer.
- [Phase 6: snapshot cost] → a test fills an 80x24 screen with placeholders of one held image and takes 100 snapshots under a release-profile time bound measured first (stop and report if the measured time is far above the FRI-613 stacking bound).
- [Phase 6: parse throughput] → measure `advance_bytes` on 64 MiB of mixed output with and without the key reader in release profile; record both numbers in the evidence; stop and report if the reader adds more than 25%.

## Revision 1: the PTY environment variable (design D10, 2026-11-28)

Verified facts (branch at `d1f14c9`, 2026-11-28):
- CC `337940938`: `Xyo(name)` is true only for `kitty(<v>)` with `v >= 0.28.0`, `kitty`, `ghostty` (exact or followed by a space). CC `352817961`: `kittyGraphics` = reply received and `Xyo(xtversionName ?? terminal)`. Walk log: `kittyGraphics=no (probe: graphics reply OK, terminal nergal 0.5.0)`.
- CC `337940938`, `M(e)`: `forced` (`CLAUDE_CODE_FORCE_TERMINAL_IMAGES` set) returns `{settled: true}` before any tmux, screen or terminal check; the probe runs only while the reading is `pending` (CC `352817961`, `ie`). CC `337946164`: the same variable settles `imageFiles` to yes. CC `353447328`: `imageFiles` is read only when `Hbn(source)` is true (file or shm source).
- `spawn_pty` (`src-tauri/src/pty.rs:816-857`) builds one `portable_pty::CommandBuilder` for every PTY: session terminals and quake shells (`agent_session` false) both pass through it. It sets `TERM` and `COLORTERM` at `pty.rs:851-852`, then `NERGAL_SESSION_ID` only for session terminals (`:853-855`), then spawns (`:857`).
- `portable-pty 0.9.0` `CommandBuilder` starts from the parent environment and has `env` (`cmdbuilder.rs:299`), `env_remove` (`:316`) and `get_env(&self, key) -> Option<&OsStr>` (`:328`).
- `KittyGate::with_limits` reads `NERGAL_DISABLE_KITTY` (`== "1"` turns kitty off) and `NERGAL_KITTY_QUERY` (`== "0"` turns the answer off) at `kitty_gate.rs:203-206`, and passes both to `with_switches` (`:213`). `DISABLE_ENV` and `QUERY_ENV` are at `kitty_gate.rs:27-28`.
- `pty.rs` attaches its test files with `#[cfg(test)] #[path = "..."] mod ...;` (`pty.rs:2604-2606`, `:3333-3343`).

Plan:
- `kitty_gate.rs`: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct KittySwitches { pub disabled: bool, pub answer_queries: bool }` with `from_values(disabled: Option<&str>, query: Option<&str>) -> Self` (the exact rules of `kitty_gate.rs:204-205`: disabled iff `Some("1")`, answer off iff `Some("0")`), `from_env()` (reads the two variables and calls `from_values`) and `forces_claude_images(self) -> bool` (`!disabled && answer_queries`). `with_limits` uses `KittySwitches::from_env()` and keeps calling `with_switches`, so the gate and the PTY read the variables with one rule.
- `pty.rs`: `const CLAUDE_IMAGES_ENV: &str = "CLAUDE_CODE_FORCE_TERMINAL_IMAGES"` and `fn apply_claude_images_env(cmd: &mut CommandBuilder, switches: KittySwitches)`: `cmd.env(CLAUDE_IMAGES_ENV, "1")` when `forces_claude_images()`, else `cmd.env_remove(CLAUDE_IMAGES_ENV)`. `spawn_pty` calls it with `KittySwitches::from_env()` right after `COLORTERM` (`pty.rs:852`), for every PTY.
- Docs: one sentence next to the kitty sentence in `docs/architecture.md`.

Interface for the test-writer: `crate::terminal::kitty_gate::KittySwitches { disabled, answer_queries }`, `KittySwitches::from_values(Option<&str>, Option<&str>)`, `KittySwitches::forces_claude_images(self)`; `crate::pty::apply_claude_images_env(&mut CommandBuilder, KittySwitches)` (crate-private, visible to a `pty.rs` child test module); read the result with `CommandBuilder::get_env`. Tests never set process variables (tests share the environment).

Review follow-up (REVIEW-revision1.md, nits 2 and 3): `spawn_pty` delegates its environment setup to `fn apply_pty_env(cmd: &mut CommandBuilder, switches: KittySwitches, session_id: Option<&str>)`, which sets `TERM`, `COLORTERM`, calls `apply_claude_images_env`, and sets `NERGAL_SESSION_ID` only for `Some` (session terminals pass `Some(session_id)`, quake shells `None`). `MISE_TRUSTED_CONFIG_PATHS` stays with `cwd` in `spawn_pty`. New tests in `src-tauri/src/pty_env_tests.rs` (the locked `pty_claude_images_tests.rs` stays untouched): a builder holding an empty value or `0` ends with `1` when on; a session terminal and a quake shell both get the variable; only the session terminal gets `NERGAL_SESSION_ID`; `TERM` and `COLORTERM` are set for both.

Risk: [the PTY and the gate read the switches differently] → one `from_values` rule for both; the test checks the edge values (`true`, `no`, empty) through `from_values`.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `cargo test --release -- --ignored` for timed tests; `rustfmt --edition 2024 --config skip_children=true --check` on changed Rust files; `npx tsc --noEmit`; `pnpm test`.
- `~/.claude/skills/work/scripts/work-gates.sh main kitty-unicode-placeholders`.
- Manual walk: tasks group Verification.

## Appendix: row/column diacritics

Source: `https://raw.githubusercontent.com/kovidgoyal/kitty/master/gen/rowcolumn-diacritics.txt` (fetched 2026-11-26, sha256 `a80368b3272c41d8b50f3f640cf4305b6423e5a1aae6b72a405129bc29425f2c`), a data table: the first field of each non-comment line. 297 code points, index 0 first, sorted ascending:

```
0305 030D 030E 0310 0312 033D 033E 033F 0346 034A 034B 034C 0350 0351 0352 0357
035B 0363 0364 0365 0366 0367 0368 0369 036A 036B 036C 036D 036E 036F 0483 0484
0485 0486 0487 0592 0593 0594 0595 0597 0598 0599 059C 059D 059E 059F 05A0 05A1
05A8 05A9 05AB 05AC 05AF 05C4 0610 0611 0612 0613 0614 0615 0616 0617 0657 0658
0659 065A 065B 065D 065E 06D6 06D7 06D8 06D9 06DA 06DB 06DC 06DF 06E0 06E1 06E2
06E4 06E7 06E8 06EB 06EC 0730 0732 0733 0735 0736 073A 073D 073F 0740 0741 0743
0745 0747 0749 074A 07EB 07EC 07ED 07EE 07EF 07F0 07F1 07F3 0816 0817 0818 0819
081B 081C 081D 081E 081F 0820 0821 0822 0823 0825 0826 0827 0829 082A 082B 082C
082D 0951 0953 0954 0F82 0F83 0F86 0F87 135D 135E 135F 17DD 193A 1A17 1A75 1A76
1A77 1A78 1A79 1A7A 1A7B 1A7C 1B6B 1B6D 1B6E 1B6F 1B70 1B71 1B72 1B73 1CD0 1CD1
1CD2 1CDA 1CDB 1CE0 1DC0 1DC1 1DC3 1DC4 1DC5 1DC6 1DC7 1DC8 1DC9 1DCB 1DCC 1DD1
1DD2 1DD3 1DD4 1DD5 1DD6 1DD7 1DD8 1DD9 1DDA 1DDB 1DDC 1DDD 1DDE 1DDF 1DE0 1DE1
1DE2 1DE3 1DE4 1DE5 1DE6 1DFE 20D0 20D1 20D4 20D5 20D6 20D7 20DB 20DC 20E1 20E7
20E9 20F0 2CEF 2CF0 2CF1 2DE0 2DE1 2DE2 2DE3 2DE4 2DE5 2DE6 2DE7 2DE8 2DE9 2DEA
2DEB 2DEC 2DED 2DEE 2DEF 2DF0 2DF1 2DF2 2DF3 2DF4 2DF5 2DF6 2DF7 2DF8 2DF9 2DFA
2DFB 2DFC 2DFD 2DFE 2DFF A66F A67C A67D A6F0 A6F1 A8E0 A8E1 A8E2 A8E3 A8E4 A8E5
A8E6 A8E7 A8E8 A8E9 A8EA A8EB A8EC A8ED A8EE A8EF A8F0 A8F1 AAB0 AAB2 AAB3 AAB7
AAB8 AABE AABF AAC1 FE20 FE21 FE22 FE23 FE24 FE25 FE26 10A0F 10A38 1D185 1D186 1D187
1D188 1D189 1D1AA 1D1AB 1D1AC 1D1AD 1D242 1D243 1D244
```
