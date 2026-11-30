## Context

FRI-613 (archived `2026-11-26-kitty-graphics-canvas`) made Nergal parse PTY output with its own termwiz parser, pass kitty actions through `KittyGate` (typed allowlist, chunk assembly, lifetime caps, quiet verbosity) and apply them with `perform_actions`. It left two gaps that block Claude Code images: queries are dropped unanswered, and termwiz ignores the `U` key, so a `U=1` transmission is an ordinary placement at the cursor (FRI-613 design D2 residual).

Claude Code 2.1.332 (installed binary, read 2026-11-26) works like this:
- Probe: `i=31,s=1,v=1,a=q,t=d,f=24;AAAA`, then a DA1. It sets `kittyGraphics=yes` only on `ESC _ G i=31 ; OK ESC \`. A second probe asks for the file medium (`t=f,f=32`).
- Transmit: `a=T,U=1,q=2,f=<24|32|100>,s,v,i,c,r` with base64 chunks; continuation chunks are `m=1,q=2` and `m=0,q=2`. `c` and `r` are at most 297.
- Placeholders: per row, `38;5;<id>` (small ids) or `38;2;R;G;B`, then per cell `U+10EEEE`, the row diacritic and the column diacritic.
- Delete: `a=d,d=I,i=<id>,q=2`.
- A mod `Image` source is `{ png }`, `{ rgba, width, height }`, `{ file, … }` or `{ shm, … }`; the format follows the source.

yazi 26.1.22 (installed binary) sends the same probe and switches to kitty placeholders when it is answered: `q=2,a=T,C=1,U=1,f=..,s=..,v=..,i=..,m=..` with no `c` or `r`, and deletes with `q=2,a=d,d=A`. chafa `-f kitty` uses direct placements (`a=T` without `U`).

Kitty protocol reference: https://sw.kovidgoyal.net/kitty/graphics-protocol/ ("Querying support", "Unicode placeholders", "Deleting images"). Row/column diacritics: `gen/rowcolumn-diacritics.txt` in the kitty repository, a data table of 297 code points (combining class 230, from Unicode 6.0.0), sorted ascending, index 0 = U+0305, 1 = U+030D, 2 = U+030E, 296 = U+1D244.

## Goals / Non-Goals

**Goals:** Claude Code mod images and yazi previews draw through kitty placeholders; `claude --debug` logs `kittyGraphics=yes`; chafa keeps working; no file access, unintended reply, crash, or unbounded memory or CPU from PTY output.

**Non-Goals:** the file, temp-file and shared-memory media (the second Claude Code probe stays unanswered); PNG for emulator placements (PNG is accepted for virtual images only, D9); decoding PNG in the backend; feature queries (`e=`); relative placements (`P`, `Q`); placement ids on virtual placements; kitty's `d=r`/`d=n` deletes; images with a virtual placement that were transmitted by a separate `a=t`; the unbounded vtparse APC buffer (FRI-629); extreme pathological inputs beyond crash, file access, replies and unbounded resources (user, 2026-11-26).

## Decisions

### D1. No fork, no upstream adoption (settled)

wezterm/termwiz stay at tag `20240203-110809-5046fc22`, unpatched.

Alternatives: fork or vendor termwiz and add `U` to `KittyImagePlacement` (every wezterm update carries the patch; ruled out with FRI-613); adopt upstream PR #7924 (open since 2026-07-11, "Need Direction Review", built on a much newer wezterm, so it means a large upgrade); wait for upstream (no date, Claude Code images stay off).

### D2. A second vtparse parser reads the ignored keys (settled)

The session owns a `KittyKeyReader`: a `vtparse::VTParser` (git dependency, same tag, the exact crate termwiz uses) with an actor that only collects `apc_dispatch` data. Both parsers run the same state machine on the same bytes, so they end the same APCs at the same bytes, across reads. The reader keeps a payload only when `KittyImage::parse_apc` accepts it, the same filter termwiz applies in its own `apc_dispatch`, so the kept list lines up 1:1 with termwiz's `Action::KittyImage` actions of that read. For each kept payload it reads `U` and `q` from the raw keys, with the last duplicate winning, as `parse_apc` does.

Pairing adds one check the settled plan did not spell out: a record is used only when its parsed `KittyImage` equals the termwiz action (`KittyImage` derives `PartialEq`). termwiz's tmux control mode (`DCS 1000 p`) bypasses vtparse, so the two can diverge there. On the first mismatch, or when no record is left, that action and the rest of the read get unpaired keys: no `U`, and no permission to answer. Without `U` the action takes the FRI-613 path, which is safe. Without the permission a query is never answered, even if its own `q` key is absent, because the `q` value Nergal saw does not belong to it. In tmux control mode termwiz re-feeds an error string instead of the original bytes on a parse error (`parser/mod.rs:86-115`), so this case is real. A divergence can cost a picture, never an unrequested reply.

`q` is needed because termwiz drops verbosity for queries (`KittyImage::Query` has no verbosity field).

Alternatives: vendored termwiz (same cost as a fork); a raw-byte scanner (FRI-613 iprev round 1 showed every divergence from vtparse is a bypass; here a divergence would only mislabel `U`, but the second vtparse is exact for the same effort); waiting for upstream.

### D3. Nergal keeps virtual images (settled)

`a=T,U=1` and `a=p,U=1` never reach the emulator. The gate emits a virtual operation and the session applies it to `VirtualImages`, a per-terminal map from image id to the image (`Arc<termwiz::image::ImageData>`: RGBA, with RGB converted as wezterm does, or the undecoded PNG of D9), its pixel size, and its virtual columns and rows.

Rules, chosen for Claude Code and yazi:
- The transmission checks are FRI-613's (direct RGB/RGBA, 1..=4096 per side, exact length, chunk assembly), plus PNG (D9). An image id of at least 1 is required, because placeholders name images by id.
- `c` and `r` are each in 1..=297. Rows above 297 cannot be addressed with diacritics. When both are absent (yazi), they are `ceil(width / cell width)` and `ceil(height / cell height)` of the image size (`s` and `v`, or the PNG header), with the cell size of the `CSI 16 t` answer (`pixel_width / cols`, `pixel_height / rows`). One given without the other is dropped.
- `x`, `y` absent or 0; `w`, `h` absent. `X`, `Y`, `z`, `p` and `C` are ignored. Tiles draw at z 0.
- One virtual placement per image id; a new `a=T,U=1` to a held id replaces the entry; `a=p,U=1` changes the columns and rows of a held id and needs explicit `c` and `r`.
- `a=p,U=1` for an id Nergal does not hold does nothing. An image sent with `a=t` goes to the emulator (FRI-613), and Nergal cannot read it back, because wezterm's image map is private. So the two-step flow of the kitty docs (`a=t`, then `a=p,U=1`) draws nothing. Claude Code and yazi send `a=T,U=1` in one action.

Alternatives: forward the transmission half to the emulator and keep a copy (doubles memory; the emulator copy is never drawn); keep a copy of every `a=t` so `a=p,U=1` can use it (doubles memory for every plain transmission); write tiles into the emulator's cells (needs placements at the placeholder positions, which brings back the clone and stacking costs of FRI-613 Revisions 1 and 2, and placeholders move as text).

### D4. Placeholders resolve in the grid snapshot

`grid_snapshot` already walks every visible cell. For each line it runs a pure resolver (`kitty_placeholder`): a cell whose text starts with `U+10EEEE` is parsed (diacritics by binary search in the 297-entry table), the kitty inference rules fill missing values from the placeholder cell directly to the left, and a missing value no rule supplies is 0. The image id comes from the foreground color, plus the third diacritic as bits 24 to 31. The resolver fits the image into its box (columns × cell width by rows × cell height), keeping the aspect ratio and centering it, and turns each cell's share into `u`/`v` fractions plus pixel padding. Adjacent cells of one row with contiguous slices merge into one run. The runs join the row's wezterm runs, so the differ, `terminal_image`, the frontend cache and the three-layer painter work unchanged. The session registers each drawn virtual image in `ImageRegistry` like a wezterm image (weak entry; the store holds the strong one). Every placeholder cell is sent with text `" "`.

Kitty's text says only "fit to the specified rectangle, its aspect ratio preserved"; centering is Nergal's choice. Claude Code sizes `c` and `r` from the image, so the fit nearly fills the box.

Alternatives: resolve in the frontend (it would need the store's ids and sizes over IPC, and the backend still owns the bytes); resolve once at print time and cache per cell (placeholders move as text; the emulator owns the cells).

### D5. Deletes also clear virtual images (settled)

A forwarded `d=a`/`d=A` empties the store and a forwarded `d=i`/`d=I` removes that id, lower case included. Kitty differs: `d=a` never touches virtual placements, and lower case keeps the image data. Nergal frees more, so memory stays smaller; yazi relies on `d=A` to clear its previews; Claude Code uses `d=I`.

Alternatives: kitty's exact semantics (virtual images survive `d=a`; nothing Nergal targets needs that).

### D6. Nergal answers valid direct queries (settled)

A query gets `ESC _ G i=<id> ; OK ESC \` when it was paired with an equal key record (D2), names an id of at least 1, has no `q` or `q=0` (kitty sends no OK under `q=1` or `q=2`), is not chunked, passes the FRI-613 transmission checks (so a PNG query stays unanswered), kitty is on, and the answer is on. `NERGAL_KITTY_QUERY=0`, read once when the gate is built like `NERGAL_DISABLE_KITTY`, turns off only the answer: kitty actions keep drawing, so chafa keeps working while probing programs fall back to sixel or iTerm2. It is the rollback for the regression in Risks without a release and without losing chafa. A terminal that reached a lifetime cap still answers: virtual images follow their own live budget (D7) and still draw there. Nergal never sends an error reply. The query is never stored and never reaches the emulator. File, temp-file and shared-memory queries fail the direct-data check and stay unanswered; the file is never opened.

Order: `perform_capping_stacks` already applies actions in batches. A reply item closes the batch: the actions before it are applied, then the reply is written to the terminal's reply writer (the `status_reply` queue writer that the OSC 7501 reply uses), then the rest follow. wezterm writes its own answers through a `BufWriter` and a thread into the same queue, after the action runs, so the kitty answer always precedes wezterm's answers to later sequences, the DA1 included. An answer wezterm wrote for a sequence before the query can still be in wezterm's thread and arrive after the kitty answer; clients match replies by type, so this is accepted.

A reply is about 15 bytes per query of at least 20 bytes, with no client-controlled text except the decimal id, so it cannot inject sequences or amplify output.

Alternatives: no answer in a capped terminal (the first draft; dropped once virtual images left the lifetime caps, because a fresh Claude Code there could still draw); widen the gate so fewer probing programs lose their pictures, by inferring `c` and `r` for direct placements from the image size (rejected: the gate keeps no per-image state, because wezterm's image cache can hand back other dimensions, FRI-613 D2, and an `a=p` names an image the gate never sized); only the `NERGAL_DISABLE_KITTY` rollback (it also turns chafa off, so a reply-only switch was added); forward the query to the emulator with verbose replies (wezterm's query path runs its loader, which reads files; FRI-613 analysis).

### D7. A live budget for virtual images (user, 2026-11-26)

Images bound for the emulator keep the FRI-613 lifetime caps, the paused notice and the stack depth cap unchanged, because wezterm's memory cannot be observed. Nergal owns virtual images exactly, so they follow a live budget instead. The gate keeps a ledger, image id → charged bytes, that mirrors the store; it is the only source of store operations, so the two cannot drift.

- Charge per image: the larger of width × height × 4, its stored byte length (a PNG can carry extra chunks) and 4 KiB. Limits: 256 MiB live and 1024 live images; each held image is one virtual placement.
- A virtual transmission to a held id is checked against the live total minus that id's charge. When it fits, the old entry is refunded and replaced. When it does not fit, it is dropped and the old entry stays.
- A delete refunds what it removes from the store (`d=a`/`d=A` everything, `d=i`/`d=I` one id).
- Over budget, the action is dropped and logged (once per terminal until the next accepted virtual transmission). The terminal is not capped and shows no notice: the budget recovers on the next delete, and the notice says images are paused until the terminal is reopened, which would be false.
- Virtual cells are not charged: a virtual placement holds no emulator cells and resolution allocates nothing per cell of its box.
- The lifetime caps and the capped state do not apply to virtual images; a disabled gate still emits nothing.
- A delete by id reaches the emulator, and counts toward the lifetime delete cap, only once the terminal has forwarded at least one transmission to the emulator. A delete of all images (`d=a`/`d=A`) reaches it, and counts, only when a transmission or a placement reached the emulator since the last `All` that reached it; a second `All` in a row finds nothing new to remove. wezterm's kitty deletes only touch kitty placements (`kitty_remove_all_placements`), so a skipped delete changes nothing there. Without this rule, yazi's `d=A` per preview would reach the 4096-delete cap and pause the terminal, also after a single `chafa` image in the same terminal. A delete by id stays on the simpler rule, because knowing which ids the emulator holds needs the per-image state that FRI-613 D2 avoids. So after one emulator transmission, 4096 Claude Code image deletes (`d=I`) in one terminal can still reach the delete cap; this is rare and accepted.
- `trip()` cancels only an emulator-bound in-flight transfer. A virtual transfer is not governed by the lifetime caps, so a cap reached between its chunks (for example by the stack check on an earlier placement in the same read) keeps it.

Bounds per terminal: 256 MiB of virtual pixels plus one in-flight transfer of at most 64 MiB (and its decoded copy); 1024 store entries. A virtual transmission costs CPU linear in its own bytes and retains nothing past the budget. Placeholder resolution costs O(visible cells) per snapshot with O(1) work per cell (table lookup, map lookup, arithmetic).

Alternatives (user decision):
- Keep the lifetime caps for virtual images (the first draft): simplest, but yazi pauses after about 130 previews of 800x600.
- Live budget that pauses the terminal when exceeded, with the notice: one rule for both kinds, but the notice would promise a pause until reopening while a delete recovers the budget.
- Live budget with a drop and no notice (chosen): a program that exceeds 256 MiB of live images loses only the new image until it deletes old ones.

### D9. PNG for virtual images only (user, 2026-11-26)

A Claude Code mod `Image` with a `{ png }` source sends `f=100`. For a virtual transmission, the gate accepts PNG when the assembled bytes start with the 8-byte PNG signature, followed by an `IHDR` chunk (length 13) whose big-endian width and height are each in 1..=4096. Nergal never decodes the PNG. The store keeps the bytes as `ImageDataType::EncodedFile`, and `terminal_image` serves them as kind 1 through the FRI-611 path that iTerm2 PNGs use: `payload_for` passes PNG, JPEG and GIF through by signature and takes the size from the header. WebKit decodes the PNG under the frontend's decoded-size budget, which counts width × height × 4 from the response header. `s` and `v` are ignored for PNG. A PNG transfer has no declared size, so the gate caps the collected bytes at 64 MiB, the in-flight bound FRI-613 already uses. Emulator placements keep dropping PNG.

Alternatives (user decision):
- Keep dropping PNG (the first draft): Claude Code `{ png }` mod images draw nothing.
- Decode PNG in the backend to RGBA: one format in the store, but a decoder on the PTY reader thread under the session lock, with decompression-bomb limits to maintain.
- Undecoded PNG served as kind 1 (chosen): no backend decoder; WebKit already decodes untrusted iTerm2 PNGs the same way.

### User decisions (2026-11-26)

The user settled the two open questions of the first draft: PNG for virtual images only, undecoded, sized from `IHDR` and served through the FRI-611 encoded path (D9); and a live budget for virtual images with refunds on delete and replacement, while emulator images keep the FRI-613 lifetime caps (D7). The over-budget rule (drop without a notice) and the delete-forwarding rule are the minimal consistent choices for that decision, recorded in D7.

### D8. The gate keeps `admit` and adds a keyed entry point

`KittyGate::admit(actions, cols, rows) -> Vec<Action>` keeps its signature and behavior (no keys, no replies, no virtual operations), so the 1436 lines of FRI-613 gate tests keep compiling and passing. A new entry point takes the actions paired with their keys and the cell size, and returns ordered items: an action for the emulator, a virtual operation, or a reply. `admit` becomes a thin wrapper that keeps only the emulator actions. The continuation check already ignores verbosity, so `m=1,q=2` continuations are accepted today; the spec now says so.

Alternatives: change `admit`'s signature (rewrites every locked FRI-613 test); a second gate for virtual images (two sets of totals for one cap).

### Byte flow

```mermaid
flowchart LR
  PTY[PTY read] --> RAW[raw bytes]
  RAW --> SYNC[DEC 2026 tracker]
  RAW --> OSC[OSC 7501 scanner]
  OSC -->|query| WQ[per-PTY write queue]
  RAW --> TP[termwiz Parser]
  RAW --> KR[KittyKeyReader: vtparse APC collector + parse_apc filter]
  TP --> PAIR[pair kitty actions with records by equality]
  KR --> PAIR
  PAIR --> G[KittyGate keyed: allowlist, chunks, Quiet, lifetime caps for emulator, live budget for virtual]
  G -->|emulator action| STACK[stack depth check]
  STACK --> EMU[terminal.perform_actions]
  G -->|virtual op| VS[VirtualImages store: RGBA or undecoded PNG]
  G -->|a=q reply, after prior batch| WQ
  EMU -->|wezterm replies via its writer thread| WQ
  EMU --> SNAP[grid_snapshot]
  VS --> RES[placeholder resolver]
  SNAP --> RES
  RES --> RUNS[image runs + blank placeholder text]
  RUNS --> CANVAS[frontend cache + paintRow layers]
```

## Risks / Trade-offs

- [tmux control mode desyncs the two parsers] → termwiz stops feeding its `VTParser` in tmux control mode (`WZ/termwiz/src/escape/parser/mod.rs:86-115`) while the key reader keeps reading raw bytes, so the two run apart until the next `ESC` resynchronizes them. The equality check and `reply_allowed` keep it safe; the cost is at most one Claude Code image drawn at the cursor after leaving tmux mode. The tmux Red test guards the reply rule; the main guarantee is the default-keys tests (no record or an unequal record → no reply).
- [`emulator_touched` is set when an action is emitted, not applied] → a placement the stack check drops later still sets it; the effect is at most one extra `d=A` reaching the emulator and counting toward the delete cap.

- [Probing programs lose their fallback] → a program that picks kitty because Nergal answers the query, and then sends something the gate drops (direct PNG `f=100`, `o=z`, file, temp-file or shared-memory media, a direct placement without `c`/`r`, `a=f`), now draws nothing where it used to fall back to sixel or iTerm2. timg is a likely case (it sends PNG over kitty; not verified, not installed here). Accepted: Claude Code and yazi draw, chafa is unaffected. `NERGAL_KITTY_QUERY=0` restores the old fallback without a release and keeps chafa's kitty images.
- [The two parsers diverge] → pairing checks equality and falls back to the FRI-613 path; the fallback can draw a Claude Code image at the cursor once, never unsafely. A test runs the Claude Code bytes split at every position.
- [Double APC and OSC buffering] → an unterminated APC, or an OSC with fewer than 64 `;`, is held by both parsers (vtparse keeps `osc.buffer` unbounded too, `WZ/vtparse/src/lib.rs:300-329`), so the pre-existing unbounded buffers (FRI-629) cost twice the bytes. Constant factor; FRI-629 cuts the bytes once before both `kitty_keys.feed` and `parse_as_vec` (`session.rs:316-317`).
- [The OK reply can land in a shell prompt] → a query shown with `cat` or arriving over ssh gets its `ESC _ G i=N ; OK ESC \` read by the line editor when the prompt returns; bash binds `ESC _` and `ESC \` to editing commands, so `Gi=N;OK` may appear on the line. It carries no CR or LF, so nothing runs; DA1 and kitty itself behave the same. `NERGAL_KITTY_QUERY=0` turns it off.
- [`admit` keeps the FRI-613 delete rule] → production uses only `admit_keyed`; `admit` (forwarding deletes with `DeleteRule::Always`) survives only for the locked FRI-613 gate tests, which therefore test a delete rule production no longer applies; the keyed tests cover the production rule.
- [Second parse costs CPU] → vtparse alone is a table-driven byte loop, lighter than termwiz's action building. A release-profile throughput check over 64 MiB of mixed output is part of verification.
- [A diacritic split from its placeholder across PTY reads is lost] → wezterm flushes printed text at the end of each `perform_actions` call and drops a leading zero-width grapheme (upstream behavior, same with `advance_bytes`). The inference rules recover a cell that lost its diacritics when its left neighbor is a placeholder of the same row; a lost row diacritic in column 0 makes that cell draw the tile of row 0. Rare (one read boundary per several KiB of placeholder text) and limited to one cell. A carry of trailing print actions across reads is possible later but delays the last printed character.
- [A program keeps more than 256 MiB of live virtual images] → the new image is dropped without a notice and logged; it draws again once the program deletes old images. Claude Code and yazi delete what they replace.
- [WebKit decodes untrusted PNG] → the same exposure as iTerm2 PNGs today; the size is checked from `IHDR` (1..=4096 per side) before the bytes are stored, and the frontend budget counts the decoded size from the header. A PNG whose `IHDR` lies about its size fails or draws wrongly in WebKit; it cannot grow backend memory past its charged byte length.
- [A PNG query stays unanswered] → queries use the emulator transmission checks; Claude Code probes with `f=24` only.
- [`d=a` removes virtual images, unlike kitty] → accepted (D5).
- [The two-step `a=t` then `a=p,U=1` draws nothing] → accepted (D3); the targeted programs send `a=T,U=1`.
- [One virtual placement per image id] → the placement id (`p`, underline color) is ignored; two virtual placements of one image show the last one's size.
- [Plain and virtual images use separate id spaces] → `a=t,i=5` and `a=T,U=1,i=5` do not replace each other. Accepted.
- [A capped terminal still answers queries] → its virtual images still draw; a program that sends direct placements there (chafa does not query) sees nothing new, and the notice tells the user.
- [Copying placeholder cells yields spaces] → accepted; kitty copies the private-use character.
- [Two virtual images with the same pixels share a hash] → the `Rgba8` hash covers the bytes only, not the size (`WZ/termwiz/src/image.rs:269-310`), so a solid 20x40 and a solid 40x20 image collide in `ImageRegistry` and `terminal_image` can serve the wrong size. Low risk: Claude Code and yazi send real pictures. Noted, not fixed.
- [The PTY write queue is unbounded] → pre-existing: `PtyWriteQueue` is an unbounded mpsc channel (`write_queue.rs:14`), and the DA1 answer already amplifies its query about 8 times. A kitty answer is smaller than its query, so it adds no amplification.

## Migration Plan

No data migration. `NERGAL_KITTY_QUERY=0` leaves every query unanswered and keeps kitty drawing, without a release. `NERGAL_DISABLE_KITTY=1` drops every kitty action, keeps the store empty and leaves every query unanswered, without a release. Rollback in a release: route `admit_keyed` to the FRI-613 behavior (no keys, no replies), which restores `kittyGraphics=no`.

## Open Questions

None. The first draft's two questions (PNG, lifetime caps for virtual images) were settled by the user on 2026-11-26 (D9, D7).

## Revision 1: Claude Code also checks the terminal name (walk, 2026-11-28)

The walk found walk steps 5.3 and 5.4 failing while every other step passed. Claude Code 2.1.332 logged `kittyGraphics=no (probe: graphics reply OK, terminal nergal 0.5.0)`: Nergal's answer arrives, but Claude Code also requires the XTVERSION name to be on a list. The list function (CC `337940938`) accepts `kitty(<version>)` from 0.28.0, `kitty` and `ghostty`, with or without a version after a space. Every other name gets `kittyGraphics=no`, so a mod `Image` shows its alt text. The research of 2026-11-26 missed this check, and D6 alone cannot turn Claude Code's images on.

Claude Code has one switch past the list: the environment variable `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`. It is in the same list of user-facing display variables as `CLAUDE_CODE_NO_FLICKER` and `CLAUDE_CODE_DISABLE_MOUSE` (CC `329195424`). When it is set, the initial readings settle `kittyGraphics` to yes without a probe (CC `337940938`, `forced`), and `imageFiles` to yes (CC `337946164`). Claude Code reads `imageFiles` only for a mod image whose source is a file or shared memory (CC `353447328`, `Hbn(source)`). Inline `{ rgba, width, height }` and `{ png }` sources do not use it.

### D10. Nergal sets the variable in its PTYs (user, 2026-11-28)

Every PTY that Nergal spawns, both session terminals and quake shells, gets `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` when kitty is on and the answer is on. When `NERGAL_DISABLE_KITTY=1` or `NERGAL_KITTY_QUERY=0` is set, the variable is removed from the PTY environment, also when the user's own environment sets it. So those two switches keep their walk results (`kittyGraphics=no`). The PTY and the gate read the same two variables through one shared switch type with one rule. Each reads them at spawn, separately; nothing changes `NERGAL_*` while Nergal runs, so both reads agree.

The quake shells get the variable too, because each has its own gate and a user can start `claude` in one.

Alternatives (user decision):
- Answer XTVERSION as kitty: every program that reads XTVERSION would see kitty and change its behavior, yazi included (it works today).
- Ask Anthropic to add Nergal to the list and keep FRI-624 In Review until then: outside Nergal's control.
- Set the variable (chosen): a Claude Code switch meant for users, and Nergal's identity does not change.

```mermaid
flowchart LR
  ENV[NERGAL_DISABLE_KITTY / NERGAL_KITTY_QUERY] --> SW[KittySwitches::from_env]
  SW --> GATE[KittyGate per terminal]
  SW --> SPAWN[spawn_pty]
  SPAWN -->|kitty on and answer on| SET[CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1]
  SPAWN -->|otherwise| DEL[variable removed]
  SET --> CC[Claude Code: kittyGraphics=yes, no probe]
```

Risks of the revision:
- [A mod image from a file or shared memory draws nothing] → the variable also tells Claude Code that the terminal reads image files. Claude Code then sends such an image with `t=f` or `t=s`, and the gate drops it, as it must. Its placeholder cells resolve to no image and stay blank, where Claude Code would otherwise show the alt text. Accepted: inline sources draw, and Nergal never opens a file named by a program.
- [Claude Code in a multiplexer or another terminal started from a Nergal shell] → the variable is inherited by tmux, screen, zellij, and by any terminal or editor launched from a Nergal shell. It skips Claude Code's tmux and screen checks, and Claude Code does not detect zellij at all. Where images do not pass through, an image box stays blank instead of showing the alt text. Accepted: rare in Nergal, and `NERGAL_KITTY_QUERY=0` removes the variable.
- [A later Claude Code renames or drops the variable] → Claude Code goes back to the probe and the list, so mods show their alt text again. Nothing breaks. The periodic CC release sweep watches for it.
- [The probe answer is now unused by Claude Code] → the variable settles `kittyGraphics` before the probe, so Claude Code sends no probe. D6 still matters for yazi and other programs that probe.
