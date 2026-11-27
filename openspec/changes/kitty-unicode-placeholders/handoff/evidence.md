# Evidence — kitty-unicode-placeholders (FRI-624)

## Plan (2026-11-26)

- Architect (opus) artifacts; user decisions: PNG only for placeholder images (undecoded, IHDR size, kind 1); live budget for Nergal-owned virtual images (256 MiB / 1024 images, refund on delete/replace, over budget drops without pausing); FRI-613 caps unchanged for emulator images; no extreme edge-case hunting.
- iprev (opus, critical): r1 REVISE (2 medium: probe regression → accepted risk + `NERGAL_KITTY_QUERY=0`; unpaired action replying → `reply_allowed` default false; 5 low applied) → r2 APPROVED (4 low applied). Reviews in `handoff/iprev/`.

## Baseline (2026-11-26)

Base main `439a141` = FRI-613 merge; its gates passed at `bd7ac40`/`c90b7c0` (clippy clean, cargo test 1516 passed / 2 ignored, rustfmt OK, tsc clean, vitest 770 passed). No pre-existing failures.

## Red (2026-11-26)

- Test-writers (sonnet, two in parallel, disjoint files): A — `kitty_apc_tests.rs` (11), `kitty_placeholder_tests.rs` (13), `kitty_virtual_tests.rs` (7) + include-only modules `kitty_apc.rs`, `kitty_placeholder.rs`, `kitty_virtual.rs` + `mod.rs` declarations; B — `kitty_gate_keyed_tests.rs` (33, incl. extended FRI-613 fuzz with `U`/`q` and the seeded ledger property test) + `session_placeholder_tests.rs` (22, incl. 2 `#[ignore]` timed tests); include lines at the end of `kitty_gate.rs` and `session.rs`.
- Spec arithmetic fix found by A: `38;2;10;11;12` names id 658188 (was 657164 in spec/tasks); corrected before locking.
- Red proof: `cargo test --no-run` fails only on missing planned symbols (E0432/E0599 for KittyKeyReader, pair, KittyKeys, KittyRecord, Parsed, PlaceholderCell, ROW_COLUMN_DIACRITICS, Tile, parse_cell, resolve_line, VirtualImage(s), VirtualOp, VirtualPixels, GateGeometry, GateItem, admit_keyed, with_switches, set_answer_queries, virtual_live_bytes, max_virtual_*, virtual_images, set_kitty_query_answers); A compiled its files against stubs with these exact signatures.
- Open in 4.1: the placeholder-snapshot timed bound (2 s) and the +25% throughput bound are measured after Green.
- Locks: handoff/.red-tests (5 files), hashes re-verified by the orchestrator.

## Green groups 1-2 (2026-11-26)

- Builder (sonnet): `vtparse` git dep (one vtparse 0.6.2 from tag 20240203-110809-5046fc22 per `cargo tree -i vtparse`), `kitty_apc.rs`, `kitty_placeholder.rs` (`[char; 297]` table), `kitty_virtual.rs`. Items carry `#[cfg_attr(not(test), allow(dead_code))]` until groups 3-4 wire them (to remove).
- Gates: `cargo build` OK; `cargo clippy -- -D warnings` (lib) no issues; locked groups 1-2 modules 81 passed in a scratch copy without the group 3-4 includes; `cargo test --no-run` errors only on group 3-4 symbols; rustfmt check OK; locks match.
