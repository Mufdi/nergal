## 1. Keymap token and focus-panel action

- [x] 1.1 Test (Red): in `src/lib/keymap.test.ts`, `parseKeys("ctrl+{")` yields ctrl only with code `Quote`; the combo signature is stable; `validateCombo` accepts it; `validateCombo("ctrl+shift+j", "focus-panel", ...)` is ok; capture of Ctrl+Quote records `ctrl+{`; `formatKeyParts("ctrl+{")` is `["Ctrl", "{"]`.
- [x] 1.2 Test (Red): in `src/stores/paneShortcuts.test.ts` with `stubDocument`, panel open: `press("focus-panel")` sets `focusZoneAtom` to `"panel"` from `"terminal"` and from `"sidebar"`, keeps `focusedIndex` with three panes, and calls the stub element's `focus` (change `stubDocument` to return the element). Panel closed: `focusZoneAtom` is unchanged, `focus` is not called, `terminalMock.focusActive` is not called, and `expandRightPanelAtom`, `toggleRightPanelAtom` and `activePanelViewAtom` keep their values.
- [x] 1.2b Test (Red): in `src/stores/paneShortcuts.test.ts`, with the panel open, `press("focus-panel")` changes nothing when `terminalFullscreenAtom` is true, when each of `zenModeAtom.open`, `conflictsZenOpenAtom` and a non-null `prZenAtom` holds, and when `activeElement` is inside the panel element (stub `contains`/`closest`; no `focus` call, no `data-nav-selected` change). Add the case with `focusZoneAtom` `"panel"` and `activeElement` outside every zone: the action focuses the panel. Restore the atoms after each case.
- [x] 1.3 Test (Red): in `src/stores/shortcuts.test.ts` (which mocks tauri), the registry has `focus-panel` with keys `ctrl+{`, the duplicate scan stays green, and `resolvedShortcutsAtom` with the override `focus-panel` -> `ctrl+shift+j` in the shared `configAtom.keymap_overrides` yields those keys (restore the config after).
- [x] 1.3b Extract the three-part Zen condition into one pure helper used by `useKeyboardShortcuts.ts` and the new handler, with a small unit test.
- [x] 1.4 Add `"{": "Quote"` to `KEY_TO_CODE` in `src/lib/keymap.ts`.
- [x] 1.5 Add the `focus-panel` entry and its guard-then-`focusZone("panel")` handler in `src/stores/shortcuts.ts`.
- [x] 1.6 Add the `focus-panel` hint in `src/components/settings/KeymapSection.tsx`, next to the `focus-terminal` hint (copy is English, copy: "two keys right of L ({ on LatAm layouts, ´ on Spanish (Spain), ' elsewhere)").
- [x] 1.7 Update `docs/patterns.md`: §1.2 Core row names `Ctrl+{` (key right of Ñ, `code: Quote`) as a deliberate exception sibling of `Ctrl+Ñ`; §1.6 table gets a NEW row for `Ctrl+{`. Do not edit `docs/shortcuts.md`.

## 2. Verification

- [x] 2.1 Run `npx tsc --noEmit` and `pnpm test`.
- [x] 2.2 n/a: no Rust changed (`cargo clippy --all-targets -- -D warnings` run clean, see handoff/evidence.md).
- [x] 2.3 Audit added comments: only WHY, no WHAT.
- [x] 2.4 Walk, built app: with 3 panes and the right panel open, `Ctrl+{` from the middle pane and from the sidebar puts keyboard focus in the panel and keeps the pane. (user walk 2026-12-02, row C1; the sidebar zone is covered by the test `src/stores/paneShortcuts.test.ts`, "focuses the open panel from the %s zone and keeps the focused pane")
- [x] 2.5 Walk, built app: with the right panel closed, the terminal in fullscreen, or a Zen/PR full view open, `Ctrl+{` does nothing. (user walk 2026-12-02, row C1 for the closed panel; fullscreen and Zen/PR views by the test `src/stores/paneShortcuts.test.ts`, "changes nothing while $name covers the panel")
- [x] 2.6 Walk, built app: rebinding `focus-panel` in Settings, Keymap works (test: `src/stores/shortcuts.test.ts`, "resolves to the user override from the shared config")
