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

## Green groups 3-4 (2026-11-26)

- Builder (sonnet): `kitty_gate.rs` (`admit_keyed`, `GateGeometry`, `GateItem`, virtual/query/PNG paths, `VirtualLedger`, `emulator_touched`, `with_switches`/`set_answer_queries`/`NERGAL_KITTY_QUERY`, `passes_plain_batches`), `session.rs` (`kitty_keys`, `virtual_images`, pairing + `apply_items`, fast path for batches without kitty actions, placeholder resolution in `grid_snapshot`), `docs/architecture.md`; dead_code allows from groups 1-2 removed.
- Deviation: the FRI-613 `admit` wrapper forwards `d=a`/`d=A`/`d=i` unconditionally (`DeleteRule::Always`) because the locked FRI-613 test `only_the_two_implemented_delete_variants_are_forwarded` sends deletes on a fresh gate; only `admit_keyed` applies the emulator-touched rule.
- Rulings on locked tests (test-writer applied, re-locked): the tmux no-`q` iteration contradicted the spec (after `ESC P 1000 p` the probe's ESC ends the DCS and a validly paired direct query is answered) → removed; the throughput baseline now replicates the pre-change `advance_bytes` (sync tracking + OSC 7501 scan + parser + gate + emulator); clippy lints in group 1-2 tests fixed (no allows on include lines). Lock file re-hashed with `git hash-object` (the test-writer had used sha1sum).
- First measurement before the fast path: throughput +51.6% against a baseline without OSC/sync; after the baseline fix and the fast path: 4.162 s vs 4.893 s baseline over 64 MiB (faster than before). Placeholder snapshots: 100 in 36 ms (bound 2 s). Default budget (256 MiB / 1024 images) and FRI-613 worst stacking pass (`cargo test --release --lib -- --ignored`: 5 passed).
- Orchestrator gates: clippy `--all-targets -D warnings` no issues; `cargo test` 1601 passed, 5 ignored; rustfmt check OK on all changed Rust files; tsc no errors (no frontend change); `cargo tree -i vtparse` single vtparse 0.6.2 from the pinned tag; work-gates: placeholders PASS, bar weakening PASS, secrets PASS, Red locks PASS (5), deps WARN (Cargo.toml adds `vtparse` at the same pinned tag; already in Cargo.lock via termwiz, no new crate).

## Reviews (2026-11-26)

- Adversarial (opus): PASS, 0 Critical, 0 Important, 5 Nit. Security (opus): PASS, 0 Critical, 0 Important, 2 Nit. Reports in `handoff/REVIEW-adversarial.md`, `handoff/REVIEW-security.md`.
- Nits fixed: FRI-613 debug property test loses its flaky 2 s wall-clock assert (property assertions kept; timing stays in the release `#[ignore]` tests; `session_kitty_tests.rs` now 4c1a895e, file locked by the archived FRI-613 change); `docs/architecture.md` module tree lists the kitty modules; `advance_bytes` doc says when each reply is queued; design Risks gain the doubled OSC buffer, the OK reply landing in a shell prompt, and `admit` keeping the FRI-613 delete rule; FRI-629 extended to OSC in Linear.
- Nit not changed: the `resolve_line` lookup tuple stays (the locked tests fix that signature); its doc comment documents the field order the type cannot name.
- Gates after fixes: clippy no issues; cargo test all pass; Red locks PASS.
