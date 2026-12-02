# Implementation Plan: focus-right-panel-shortcut

> Symbols verified 2026-12-02 by reading the worktree.

## Verified codebase facts (do not re-assume)

Governing invariant: the shortcut acts only when the panel is visible to the user and DOM focus is not already inside it.

- `src/stores/shortcuts.ts:216-244` `focusZone(zone)` sets `focusZoneAtom` first (line 217), then returns early when `[data-focus-zone='<zone>']` is missing. It does not touch `paneLayoutAtom`.
- `src/stores/shortcuts.ts:200-204` `getVisibleZones()` already uses `document.querySelector("[data-focus-zone='panel']")` as the "panel is open" check.
- `src/stores/shortcuts.ts:478` `focus-terminal` entry is the model: `{ id, label, keys: "ctrl+ñ", category: "navigation", keywords, handler }`. It has no `scope`, so it is global.
- `src/lib/keymap.ts:7-32` `KEY_TO_CODE` has `ñ: "Semicolon"` and no `Quote` entry. `CODE_TO_KEY` is the inverted map, so capture and rebind need no other change.
- `src/lib/keymap.ts:144-163` `formatKeyParts` falls through to `p.toUpperCase()`, which renders `{` unchanged.
- `src/lib/keymap.ts:173-177` `LOCKED_SHORTCUT_IDS` lists only the command palette and `session-1..9`. A new id is rebindable by default.
- `src/lib/keymap.ts:182-190` `RESERVED_COMBOS` has nothing on Quote.
- `src/hooks/useKeyboardShortcuts.ts:308-317` quake matches `e.key === "}"` or Shift+BracketRight. It does not collide with Ctrl+Quote.
- `src/stores/paneShortcuts.test.ts:55-68` `stubDocument(visibleZones)` stubs `querySelector` per zone; `press(id)` calls the registry handler.
- `src/stores/shortcuts.test.ts:17-44` scans the registry for duplicate code and modifier combos.

## Files to touch

- `src/lib/keymap.ts`: add the token `"{": "Quote"` with a WHY comment (the token names the key right of Ñ, which types `{` with AltGr on es-ES and without a modifier on LatAm layouts).
- `src/stores/shortcuts.ts`: add a `focus-panel` entry after `focus-terminal`, with a small handler `focusPanelIfOpen`.
- `src/components/settings/KeymapSection.tsx`: add a `focus-panel` hint next to the `focus-terminal` one (around line 374), with the anchor copy "two keys right of L ({ on Spanish/LatAm layouts, ' elsewhere)", like the `focus-terminal` hint.
- `docs/patterns.md`: in the §1.2 Core row, list `Ctrl+{` (key right of Ñ, `code: Quote`) as a deliberate exception sibling of `Ctrl+Ñ`, so it does not read as a placeholder or a policy violation. Add a NEW row for `Ctrl+{` to the §1.6 "Navigation tiers" table (tier "Between modules", mechanism `shortcuts.ts`: `focus-panel`); do not edit the `Alt+←/→` cell.
- Do NOT edit `docs/shortcuts.md`.

- `terminalFullscreenAtom` is already imported in `src/stores/shortcuts.ts`; `zenModeAtom` lives in `src/stores/zenMode.ts:53`.
- In terminal fullscreen the right panel stays mounted behind the terminal (`Workspace.tsx:393-398`), so the DOM check alone passes while the panel is invisible.
- `src/stores/shortcuts.ts:206-214` `detectCurrentZone()` reads the DOM active element, then falls back to the stored zone.

## Execution order

1. Write the red tests (task group 1).
2. Add the keymap token.
3. Add the handler `focusPanelIfOpen`. Return early when any of these holds: `[data-focus-zone='panel']` is absent, `terminalFullscreenAtom` is true, the canonical Zen condition `zenState.open || conflictsZenOpenAtom || prZenAtom !== null` holds (today inline at `src/hooks/useKeyboardShortcuts.ts:53`; extract it into one pure helper that both that hook and the new handler call), or `panelEl.contains(document.activeElement)` for the queried `[data-focus-zone='panel']` element (DOM truth, never the atom: `detectCurrentZone()` falls back to a stale atom when focus sits outside every zone, for example after the command palette closes; `focusZone` would also reset `data-nav-selected` to the first row). Otherwise call `focusZone("panel")`. The guard must run before `focusZone`, which sets the atom first.
4. Add the Keymap hint, then update `docs/patterns.md`.
5. Run the verification commands.

## Risks

- On a Spanish layout Quote is a dead-key accent key. The code match is layout-independent. Mitigation: the walk check runs in the built app.
- On a US layout the same physical key is `'`, but the badge shows `{`. Mitigation: the Settings hint names the physical key. Extending `initKeyboardLayoutLabels` to Quote is not done: WebKitGTK lacks `navigator.keyboard.getLayoutMap`, so it would change nothing on Linux. Accepted risk.
- Windows AltGr (Ctrl+Alt) does not match. Windows is frozen, so this is out of scope.
