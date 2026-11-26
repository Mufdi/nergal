# Evidence — kitty-unicode-placeholders (FRI-624)

## Plan (2026-11-26)

- Architect (opus) artifacts; user decisions: PNG only for placeholder images (undecoded, IHDR size, kind 1); live budget for Nergal-owned virtual images (256 MiB / 1024 images, refund on delete/replace, over budget drops without pausing); FRI-613 caps unchanged for emulator images; no extreme edge-case hunting.
- iprev (opus, critical): r1 REVISE (2 medium: probe regression → accepted risk + `NERGAL_KITTY_QUERY=0`; unpaired action replying → `reply_allowed` default false; 5 low applied) → r2 APPROVED (4 low applied). Reviews in `handoff/iprev/`.

## Baseline (2026-11-26)

Base main `439a141` = FRI-613 merge; its gates passed at `bd7ac40`/`c90b7c0` (clippy clean, cargo test 1516 passed / 2 ignored, rustfmt OK, tsc clean, vitest 770 passed). No pre-existing failures.
