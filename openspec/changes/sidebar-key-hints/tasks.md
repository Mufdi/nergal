## 1. Hint helpers

- [x] 1.1 Test (Red): all `sidebar-key-hints` scenarios: the hint list, the `classifySidebarEntry` scenarios (launch, mouse entry, Alt+← after an in-zone click, keyboard jump, leave), the `nextHintsArmed` scenarios and the `sidebarHintMode` scenarios (collapsed, width thresholds) and the five `chordHintKeys` scenarios, in `src/lib/sidebarHints.test.ts`
- [x] 1.2 Add `src/lib/sidebarHints.ts` with `sidebarRowHints()`, `nextHintsArmed(prev, event)` (events `keyboard-entry`, `key-in-zone`, `zone-left`) and `classifySidebarEntry({prevZone, nextZone, keyboardSignal})` returning `"keyboard-entry" | "zone-left" | "none"` and `sidebarHintMode(collapsed, focusZone, armed, widthPx)` returning `"full" | "keys" | "hidden"` (full at 200 px or more, keys at 120 to 199 px, hidden below 120 px) and `chordHintKeys(registry, id)`
- [x] 1.3 In `chordHintKeys`, reuse `isChord` and `chordContinuation` from `src/lib/keymap.ts`; resolve the leader from the `leader` registry entry, defaulting to `ctrl+space`

## 2. Sidebar strip (FRI-649)

- [x] 2.1 Screenshot check: expanded sidebar with focus vs the "The sidebar lists the row actions" requirement (user walk 2026-12-02, row F1)
- [x] 2.2 In `Sidebar.tsx`, render `HintBar` with one `Hint` per `sidebarRowHints()` entry after the scroll container inside the workspaces card, gated by `sidebarHintMode`
- [x] 2.3 Add a one-shot `sidebarKeyboardEntryAtom` that the keyboard entry points set before they switch the zone: the `Alt+←`/`Alt+→` walk handler and the keyboard jump to a workspace; set it only when the previous zone is not `"sidebar"`. In `Sidebar.tsx`, on each `focusZoneAtom` change call `classifySidebarEntry`, dispatch the result to `nextHintsArmed`, then clear the atom. Clear the atom on every mousedown in the sidebar. Dispatch `key-in-zone` from the arrow and `Enter` branches of `handleSidebarKeyDown`. The launch focus in `Workspace.tsx` does not set the atom
- [x] 2.4 Measure the workspaces card width with a `ResizeObserver` attached through a callback ref, because the card unmounts when the sidebar collapses; pass the width to `sidebarHintMode`; in `"keys"` mode render `Hint` chips without labels
- [x] 2.5 In a `useLayoutEffect` on strip mount, call `scrollIntoView({block: "nearest"})` on `[data-focus-zone='sidebar'] [data-nav-selected='true']`

## 3. Tasks header hint (FRI-650)

- [x] 3.1 Screenshot check: Tasks header with a completed task vs the "Tasks header shows the clear-completed shortcut" requirement (user walk 2026-12-02, row F2)
- [x] 3.2 In `TasksIsland.tsx`, read `resolvedShortcutsAtom`, call `chordHintKeys`, and render one `Kbd size="sm"` per key before the clear-completed icon when `hasCompleted`; make the island an `@container` and show the chips only from `@[240px]`
- [x] 3.3 Wrap the header chips in an `aria-hidden` element so the button accessible name does not change

## 4. Verification

- [x] 4.1 `npx tsc --noEmit`
- [x] 4.2 `pnpm test`
- [x] 4.3 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (unchanged Rust, run for the gate) (passed on the batch branch, 2026-12-02)
- [x] 4.4 `openspec validate sidebar-key-hints`
- [x] 4.4b Add the keyboard-gated sidebar variant of `HintBar` to `docs/design.md` §3.4
- [x] 4.5 Added comments audited (WHY only); no voseo; no real machine paths in repo files
- [x] 4.6 Walk: on a fresh launch the strip is hidden; `Alt+←` into the sidebar shows `↑↓`, `↵`, `Ctrl+↵`, `R`, `D` with labels; clicking a session row opens the session without the list jumping (user walk 2026-12-02, row F1). A mouse entry does not arm the strip, `Alt+←` after an in-zone click and a jump from the terminal arm it, leaving the zone disarms it, and narrow widths drop the labels then hide it (tests: `src/lib/sidebarHints.test.ts`, `classifySidebarEntry`, `nextHintsArmed` and the `sidebarHintMode` width cases; `src/lib/sidebarHintsEntry.test.ts`, "arms the strip when the jump enters the sidebar from the terminal")
- [x] 4.7 Walk: with the sidebar at least 240 px wide and a completed task, the Tasks header shows `Ctrl+Space` `T` (user walk 2026-12-02, row F2). The chips follow a rebound `leader` or continuation key (tests: `src/lib/sidebarHints.test.ts`, `chordHintKeys` "follows a rebound leader" and "follows a rebound continuation")
