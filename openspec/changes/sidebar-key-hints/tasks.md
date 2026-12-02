## 1. Hint helpers

- [x] 1.1 Test (Red): all `sidebar-key-hints` scenarios: the hint list, the `classifySidebarEntry` scenarios (launch, mouse entry, Alt+← after an in-zone click, keyboard jump, leave), the `nextHintsArmed` scenarios and the `sidebarHintMode` scenarios (collapsed, width thresholds) and the five `chordHintKeys` scenarios, in `src/lib/sidebarHints.test.ts`
- [x] 1.2 Add `src/lib/sidebarHints.ts` with `sidebarRowHints()`, `nextHintsArmed(prev, event)` (events `keyboard-entry`, `key-in-zone`, `zone-left`) and `classifySidebarEntry({prevZone, nextZone, keyboardSignal})` returning `"keyboard-entry" | "zone-left" | "none"` and `sidebarHintMode(collapsed, focusZone, armed, widthPx)` returning `"full" | "keys" | "hidden"` (full at 200 px or more, keys at 120 to 199 px, hidden below 120 px) and `chordHintKeys(registry, id)`
- [x] 1.3 In `chordHintKeys`, reuse `isChord` and `chordContinuation` from `src/lib/keymap.ts`; resolve the leader from the `leader` registry entry, defaulting to `ctrl+space`

## 2. Sidebar strip (FRI-649)

- [ ] 2.1 Screenshot check: expanded sidebar with focus vs the "The sidebar lists the row actions" requirement
- [x] 2.2 In `Sidebar.tsx`, render `HintBar` with one `Hint` per `sidebarRowHints()` entry after the scroll container inside the workspaces card, gated by `sidebarHintMode`
- [x] 2.3 Add a one-shot `sidebarKeyboardEntryAtom` that the keyboard entry points set before they switch the zone: the `Alt+←`/`Alt+→` walk handler and the keyboard jump to a workspace; set it only when the previous zone is not `"sidebar"`. In `Sidebar.tsx`, on each `focusZoneAtom` change call `classifySidebarEntry`, dispatch the result to `nextHintsArmed`, then clear the atom. Clear the atom on every mousedown in the sidebar. Dispatch `key-in-zone` from the arrow and `Enter` branches of `handleSidebarKeyDown`. The launch focus in `Workspace.tsx` does not set the atom
- [x] 2.4 Measure the workspaces card width with a `ResizeObserver` attached through a callback ref, because the card unmounts when the sidebar collapses; pass the width to `sidebarHintMode`; in `"keys"` mode render `Hint` chips without labels
- [x] 2.5 In a `useLayoutEffect` on strip mount, call `scrollIntoView({block: "nearest"})` on `[data-focus-zone='sidebar'] [data-nav-selected='true']`

## 3. Tasks header hint (FRI-650)

- [ ] 3.1 Screenshot check: Tasks header with a completed task vs the "Tasks header shows the clear-completed shortcut" requirement
- [x] 3.2 In `TasksIsland.tsx`, read `resolvedShortcutsAtom`, call `chordHintKeys`, and render one `Kbd size="sm"` per key before the clear-completed icon when `hasCompleted`; make the island an `@container` and show the chips only from `@[240px]`
- [x] 3.3 Wrap the header chips in an `aria-hidden` element so the button accessible name does not change

## 4. Verification

- [x] 4.1 `npx tsc --noEmit`
- [x] 4.2 `pnpm test`
- [ ] 4.3 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (unchanged Rust, run for the gate)
- [x] 4.4 `openspec validate sidebar-key-hints`
- [x] 4.4b Add the keyboard-gated sidebar variant of `HintBar` to `docs/design.md` §3.4
- [x] 4.5 Added comments audited (WHY only); no voseo; no real machine paths in repo files
- [ ] 4.6 Walk: on a fresh launch the strip is hidden. Click a session row with the mouse; the strip does not appear and the click opens the session. Press `Alt+←` to enter the sidebar; the strip shows `↑↓`, `↵`, `Ctrl+↵`, `R`, `D` with labels, and the selected row stays visible. With the strip visible, click a workspace header to expand or collapse it; the strip stays and the list does not move. With the strip visible, press `←`/`→` on a workspace row; it still shows. Click a session row; the session opens (the strip disappears with the zone change). After clicking in the sidebar, press `Alt+←` again from the terminal; the strip shows. Leave the sidebar, then from the terminal press `Ctrl+Shift+1`; the strip shows. Narrow the sidebar: labels drop, then the strip hides.
- [ ] 4.7 Walk: with the sidebar at least 240 px wide and a completed task, the Tasks header shows `Ctrl+Space` `T`. Rebind `leader` or `clear-completed-tasks` in Settings; the header chips update. Narrow the sidebar below 240 px; the chips hide and the header buttons stay visible.
