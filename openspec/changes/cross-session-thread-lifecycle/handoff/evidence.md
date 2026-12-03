---
type: evidence
feature: cross-session-thread-lifecycle
---

# Evidence — cross-session-thread-lifecycle (FRI-658)

> Append-only, one section per task group or session. Never paste secret values.

## Planning (2026-12-03)

- iprev (opus): R1–R5 REVISE, every finding applied. Round 4 hit the convergence rule on the requeue mechanism; it was redesigned around the agent owner and round 5 confirmed the redesign holds. Reviews in `handoff/iprev/`.
- `openspec validate`: green (two warnings for requirements over 500 characters, non-blocking).

## Baseline (2026-12-03)

Branch `fri-658-thread-lifecycle` from `67e3a60f` (main).

- CI on main (`c6174f6e`, the last code commit; `67e3a60f` is docs only): clippy and `cargo test` green, the Windows and macOS compile gates green. Only `cargo fmt --check` failed: module order in `src-tauri/src/agents/codex/mod.rs`.
- Fixed before the build in its own commit `3e481075` (one line, rustfmt order). Local `cargo fmt --check` now clean.
- No other pre-existing failure recorded.
