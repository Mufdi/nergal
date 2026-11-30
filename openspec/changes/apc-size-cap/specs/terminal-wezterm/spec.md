## ADDED Requirements

### Requirement: Nergal bounds the body of every APC string

The system SHALL pass every PTY read through an APC guard before either parser sees it. The guard SHALL count the body bytes of an APC string that the `vtparse` state machine keeps: every byte from `0x00` to `0x17`, `0x19`, and `0x1c` to `0x7f`. The guard SHALL recognize `ESC _` the way the parser does: bytes the parser's escape state ignores or executes between `ESC` and `_` (`0x00-0x17`, `0x19`, `0x1c-0x1f`, `0x7f`, `0xa0-0xff`, and further ESC) SHALL NOT prevent the APC from opening. The count SHALL carry across reads. When the count reaches 96 MiB (100,663,296 bytes), the guard SHALL replace the next kept byte with CAN (`0x18`), so the parser ends the APC and returns to ground state. The guard SHALL then drop every further byte of that APC body, and SHALL forward the first byte that would have ended the APC unchanged. Those bytes are ESC, CAN, SUB, and `0x80` to `0x9f`. The guard SHALL hand the same guarded bytes to termwiz's parser and to the second `vtparse` parser that collects kitty keys, so both end the APC at the same byte. A body under the cap SHALL pass through byte for byte. The cap SHALL apply to every APC, kitty or not.

#### Scenario: An oversized APC is cut and memory stays bounded

- **GIVEN** a terminal session with no APC open
- **WHEN** the PTY output carries `ESC _ X` followed by 200 MiB of `A` bytes and no terminator
- **THEN** the bytes the parsers receive SHALL hold at most 96 MiB of APC body followed by one CAN
- **AND** neither parser SHALL hold more than 96 MiB of APC data at any point

#### Scenario: A kitty image sent in one APC still works

- **GIVEN** a kitty transmission `ESC _ G a=T,f=32,s=512,v=512,i=7 ; <base64 of 1 MiB of raw RGBA> ESC \` in a single APC
- **WHEN** the PTY output carries it
- **THEN** the guard SHALL pass every byte unchanged
- **AND** termwiz SHALL produce one kitty action for image 7, as it does without the guard

#### Scenario: A chunked kitty image still works

- **GIVEN** a transmission split into APCs of 4096 payload bytes, with `m=1` on every chunk but the last
- **WHEN** the PTY output carries all chunks, in reads split at arbitrary byte positions
- **THEN** the guard SHALL pass every byte unchanged
- **AND** termwiz SHALL produce one kitty action per chunk

#### Scenario: The count carries across reads

- **GIVEN** an APC body of cap minus 10 bytes already received in earlier reads
- **WHEN** a later read carries 20 more body bytes
- **THEN** the first 10 bytes SHALL pass unchanged
- **AND** the eleventh byte SHALL become CAN, and the other 9 SHALL be dropped

#### Scenario: Text after the oversized APC renders

- **GIVEN** a read that carries an APC body of cap plus 1,000 bytes, then `ESC \`, then `hello`
- **WHEN** the session processes it
- **THEN** the grid SHALL show `hello` at the cursor
- **AND** the lone `ESC \` SHALL leave no visible character

#### Scenario: The side collector stays aligned with termwiz

- **GIVEN** an oversized non-kitty APC followed by `ESC _ G a=T,U=1,q=2,f=32,s=1,v=1,i=42,c=1,r=1 ; AAAAAA== ESC \`
- **WHEN** the session processes the guarded bytes
- **THEN** exactly one kitty action SHALL be parsed
- **AND** it SHALL be paired with a record whose `U` is `1`

#### Scenario: A new APC after the cut counts from zero

- **GIVEN** an oversized APC that the guard cut and ended with `ESC \`
- **WHEN** a normal APC of 100 bytes follows
- **THEN** the guard SHALL pass the 100 bytes unchanged

#### Scenario: An escape sequence split by controls still opens an APC

- **WHEN** the PTY output carries `ESC`, then `0x00`, then `_`, then a body past the cap
- **THEN** the guard SHALL treat it as an APC and cut it at the cap

#### Scenario: Bytes the escape state ignores still open an APC

- **WHEN** the PTY output carries `ESC`, then `0xff`, then `_`, then a body past the cap
- **THEN** the guard SHALL cut it at the cap
- **AND** the same holds with `0x7f` or `0xa5` in place of `0xff`

#### Scenario: A cut chunked kitty APC sends no reply

- **GIVEN** a session cap of 74 bytes and a kitty transmission `ESC _ G a=t,f=32,s=100,v=100,i=9,q=0,m=1 ;` (34 body bytes) with a base64 body past the cap and no terminator, so the cut chunk holds 40 base64 characters
- **WHEN** the guard cuts it and the session processes the result
- **THEN** the session SHALL queue no kitty reply to the PTY
- **AND** the gate SHALL hold an open transfer before the next kitty action arrives
- **AND** a later kitty action that is not a continuation, such as `ESC _ G a=d ESC \`, SHALL drop the open transfer, so a following `m=0` chunk SHALL NOT join it

#### Scenario: A cut chunked query sends no reply

- **WHEN** the same cut applies to `ESC _ G a=q,i=9,q=0,m=1 ;` (18 body bytes) with a session cap of 58 bytes and a body past the cap
- **THEN** the session SHALL queue no kitty reply to the PTY
