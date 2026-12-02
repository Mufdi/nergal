# Evidence: sidebar-key-hints

## Build gates
- `pnpm exec vitest run src/lib/sidebarHints.test.ts`: 19 passed (locked Red test, unedited).
- `tsc --noEmit`: No errors found.
- `pnpm test`: 126 files, 1359 tests passed (run before the tsconfig lib bump, helper unchanged after).
- `openspec validate sidebar-key-hints`: valid (one pre-existing warning: long requirement text).
- Rust untouched: clippy/cargo test not run.

## Deviation
- The locked test uses `Array.prototype.at`, which failed `tsc` under lib ES2021 (TS2550). The test cannot be edited, so `tsconfig.json` lib moved to ES2022 (target unchanged).

## UI brief
- Pattern: keyboard-gated `HintBar` (existing component, design.md §3.4) at the bottom of the workspaces card; `Kbd size="md"` in the strip, `size="sm"` chips in the Tasks header. No new tokens or components.
- States: hidden (default, collapsed, unarmed, <120 px), keys only (120-199 px), full labels (>=200 px); Tasks chips only with a completed task and a container >= 240 px.
- Platform: callback-ref ResizeObserver (survives collapse), useLayoutEffect scrollIntoView block nearest on strip mount, Tailwind 4 `@container` / `@[240px]`.
- A11y: chips wrapped in `aria-hidden` so the header button name is unchanged; no new key handling.
- Arming: `sidebarKeyboardEntryAtom` one-shot, set in `focusZone()` (Alt+arrows walk) and the keyboard jump; cleared on every sidebar mousedown and after each zone change.

## Orchestrator gates (2026-12-02)

Builder's tsconfig lib bump (ES2021→ES2022) reverted by the orchestrator; test-writer replaced .at(-1) with index access in the locked test and re-locked. tsc clean. work-gates.sh 1836a7be: 6a-6d PASS, Red locks PASS.
