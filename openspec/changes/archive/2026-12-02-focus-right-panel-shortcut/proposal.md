Linear: FRI-648

## Why

With several panes open, reaching the right panel by keyboard takes several `Alt+→` presses, because the walk crosses every pane first. `Ctrl+Ñ` already jumps straight to the terminal, but the panel has no matching key.

## What Changes

- Add the action `focus-panel` ("Focus Right Panel", category navigation) bound by default to `Ctrl+{`.
- `Ctrl+{` is the physical key right of Ñ, matched by `event.code === "Quote"` with only Ctrl held.
- When the right panel is open, the action moves keyboard focus into the panel zone. The focused pane does not change.
- When the right panel is closed, or covered by terminal fullscreen or Zen mode, the action does nothing. It also does nothing when the panel zone already has focus. It does not open the panel and it does not change `focusZoneAtom`.
- Add the `{` token to the keymap parser so `ctrl+{` parses, records and rebinds like any other combo.
- Add a Settings, Keymap hint under the row, like the one `focus-terminal` has, that names the physical key.
- Update `docs/patterns.md`: list `Ctrl+{` (key right of Ñ, `code: Quote`) in the §1.2 Core row as a deliberate exception sibling of `Ctrl+Ñ`, and add a new row for it to the §1.6 "Navigation tiers" table.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `keyboard-shortcuts`: adds the requirement "Focus right panel shortcut".

## Impact

- `src/stores/shortcuts.ts`: new registry entry and handler.
- `src/lib/keymap.ts`: new `{` to `Quote` token.
- `src/components/settings/KeymapSection.tsx`: hint for `focus-panel`.
- `docs/patterns.md`: §1.2 and §1.6 text.
- Tests: `src/stores/paneShortcuts.test.ts`, `src/lib/keymap.test.ts`, `src/stores/shortcuts.test.ts`.
- `docs/shortcuts.md` stays untouched.
