## Context

Nergal feeds each PTY read to two parsers in `Session::advance_bytes`. Termwiz's `Parser` produces the terminal actions. A second `vtparse` parser (`KittyKeyReader`) collects APC data to recover kitty keys that termwiz drops (FRI-624).

Both parsers use `vtparse` 0.6.2 from the wezterm git tag pinned in `Cargo.lock`. Its `ApcPut` action pushes each body byte into `apc_data`, an unbounded `Vec<u8>`. Nothing limits it until the APC ends. The kitty gate caps images only after an APC ends, so it does not help here.

Nergal does not fork wezterm or termwiz (decision recorded in FRI-613). The fix must live in Nergal.

How `vtparse` treats an APC, verified in `transitions.rs`:

- `ESC _` starts an APC. The escape state moves to `ApcString` on `0x5f`. The escape state also stays put on C0 controls, so `ESC`, a control, then `_` starts one too.
- In `ApcString`, bytes `0x00-0x17`, `0x19`, `0x1c-0x7f` are kept. BEL (`0x07`) is kept, not a terminator.
- Bytes `0xa0-0xff` are ignored: they stay in the state and are not stored.
- `ESC`, CAN (`0x18`), SUB (`0x1a`), and `0x80-0x9f` leave the state. Leaving runs the exit action, which dispatches the data collected so far.
- CAN and SUB go to ground. ESC goes to escape. `0x9c` goes to ground.
- The escape state (`transitions.rs:68-91`) keeps its state on `0x00-0x17`, `0x19`, `0x1c-0x1f`, `0x7f`, `0xa0-0xff`, and ESC. `0x20-0x2f` goes to escape-intermediate. `0x30-0x7e` goes to ground or to a string state, except `_`, which opens the APC. CAN, SUB, and `0x80-0x9f` leave to ground or a string state. A guard that sends any of the keep-state bytes to ground misses `ESC 0xff _`.

## Goals / Non-Goals

**Goals:**

- Bound APC memory in both parsers to one constant.
- Keep both parsers fed with identical bytes, so FRI-624 pairing stays aligned.
- Keep legitimate kitty transfers (Claude Code, yazi, chafa) unchanged.
- Add near-zero cost on the common path.

**Non-Goals:**

- Bounding OSC, DCS, or CSI strings. Termwiz bounds some of them, and the issue covers only APC.
- Changing the kitty gate lifetime caps.
- Dropping the whole oversized APC. The parser dispatches the first cap bytes; see the trade-offs.

## Decisions

### 1. A byte guard in front of both parsers

`apc_guard.rs` holds a four-state machine: ground, escape, in-APC with a body count, and dropping. `advance_bytes` runs it once per read and hands its output to termwiz and to the key reader. A guard in front gives both parsers identical bytes, so alignment holds by construction. The existing `ProgramStatusScanner` already scans the same stream in `advance_bytes`, so the pattern is known in this codebase.

The guard returns `Cow<[u8]>`. It borrows the input when it changes nothing, so a normal read costs one pass and no copy.

**Alternatives considered:**

- *Cap inside each parser's actor.* Rejected: the collector actor sees data only at `apc_dispatch`, after the `Vec` has grown. Termwiz's actor is inside the dependency.
- *Upstream cap in `vtparse`.* Rejected: it needs a fork or a wait on upstream. We do not fork.
- *Wrap the reader and cap the read stream by total bytes.* Rejected: it would also cap legitimate large output.

### 2. Abort with CAN at the cap, then drop the tail

At the cap, the guard emits CAN in place of the next kept byte. `vtparse` ends the APC at CAN and returns to ground, so `apc_data` never passes the cap. The guard then drops body bytes until a byte that ends the APC (ESC, CAN, SUB, `0x80-0x9f`) and forwards that byte unchanged. Dropping stops the rest of the body from printing as text.

**Alternatives considered:**

- *Stop forwarding body bytes but keep the APC open.* Same memory bound. It needs no CAN, but the parser stays in `ApcString` while the guard drops, so state tracking gets harder to reason about. CAN puts the parser in ground at a known point.
- *Replace the whole APC with nothing.* Rejected: bytes already forwarded cannot be taken back, and holding the body back to decide would need a buffer as large as the cap.
- *Inject ESC `\` at the cap.* Rejected: ESC in `ApcString` also dispatches, but CAN leaves no pending escape state, so a later `\` byte cannot combine with it.

### 3. Cap value: 96 MiB

The kitty gate caps a single PNG transmission at `MAX_PNG_BYTES`, 64 MiB (`kitty_gate.rs:30`). Base64 grows data by 4/3, so 64 MiB becomes about 85.4 MiB, plus keys. 96 MiB is the next round value above that. A single unchunked APC that the gate would accept therefore passes the guard.

Both parsers keep up to 96 MiB of `apc_data`. When the APC ends, termwiz (`parser/mod.rs:217`) and the key reader (`kitty_apc.rs:66`) each call `KittyImage::parse_apc`. For direct data it does not decode base64. It copies the payload into a `String` (`termwiz/src/escape/apc.rs:116`). The reader's `KittyRecord` and termwiz's `Action` then coexist until `pair`, and the gate decodes later, up to 64 MiB. The realistic peak is about 96 x 3 + 64 MiB per session plus baseline, roughly 350 MiB. That is a fixed bound, against the unbounded growth today.

**Alternatives considered:**

- *4096 bytes (the kitty spec chunk size).* Rejected: programs that send one large APC would break, and the gate already accepts them.
- *The gate's 256 MiB lifetime cap.* Rejected: it bounds many transmissions, not one APC, and it would let one APC take 256 MiB per parser.

### 4. The guard follows `vtparse`, not the ECMA-48 text

The guard counts only the bytes `ApcPut` keeps, and ends the APC at the same bytes `vtparse` does. A mismatch in the safe direction is fine: the guard opens an APC the parser did not, and then cuts only after 96 MiB of body. The unsafe direction is a parser in an APC that the guard missed. The guard enters escape on every ESC, including inside a UTF-8 sequence the parser swallows, so it sees every APC the parser sees.

```mermaid
stateDiagram-v2
    [*] --> Ground
    Ground --> Esc: ESC
    Esc --> Esc: C0 controls except CAN and SUB, 0x7f, 0xa0-0xff, ESC
    Esc --> InApc: "_"
    Esc --> Ground: CAN, SUB, 0x20-0x7e except _, 0x80-0x9f
    InApc --> InApc: kept byte, count below cap
    InApc --> Dropping: kept byte at cap (emit CAN)
    InApc --> Esc: ESC
    InApc --> Ground: CAN, SUB, 0x80-0x9f
    Dropping --> Dropping: kept byte or 0xa0-0xff
    Dropping --> Esc: ESC
    Dropping --> Ground: CAN, SUB, 0x80-0x9f
```

## Risks / Trade-offs

- [The parser dispatches the first 96 MiB of the cut APC] → Termwiz and the key reader parse it as a kitty image only if it starts with `G`. The gate's existing budgets then reject or cap it. Both parsers see the same bytes, so pairing holds.
- [The guard and `vtparse` drift apart in a later wezterm tag] → The guard tests encode the verified state table. A tag bump runs them.
- [An extra pass over every PTY read] → One byte loop with a borrowed result. The guard has its own margin: at most 10 percent over the pipeline as it stands before this change, measured with the existing 64 MiB throughput test, on top of the key reader's 25 percent budget.
- [A cut kitty APC with `m=1` leaves a chunked transfer open] → The gate rejects direct PNG (`kitty_gate.rs:735`), so only raw RGBA or RGB transfers open one. It opens a transfer only if the truncated base64 decodes (`take_first_chunk`, `kitty_gate.rs:850-855`). A non-kitty APC produces no termwiz action (`parser/mod.rs:217-220`) and never reaches the gate, so it does not close the transfer. Only a later kitty action takes and drops it (`kitty_gate.rs:316`, `kitty_gate.rs:349`), and a later `m=0` chunk joins it. No reply is at risk: only a query yields a reply (`kitty_gate.rs:421-424`), and never while more data follows. The transfer holds at most the existing budgets, and the gate has no timer.
- [A legitimate APC over 96 MiB is cut] → Accepted. The gate refuses such an image already (64 MiB cap).

## Migration Plan

No data or config migration. Rollback is a revert of the commit.

## Open Questions

None.
