# Plan: tracker-panel-search

## Decisions

**One field, two panels.** A shared component `src/components/tracker/TrackerSearchField.tsx` holds the input, its clear button and its own keys. A pure `src/lib/trackerSearch.ts` normalizes and matches. Alternative: a copy in each panel, as most of the ClickUp and Linear code is today. The keys here are the same, so a copy would only drift.

**Filter place.** The text applies after the present filters and before the top-level rows are chosen, so a matching sub-issue whose parent is out becomes a top-level row by the present rule. A child map stays complete: a matching parent still lists all its children. Alternative: filter the rendered rows; it would leave empty groups and hide sub-issues.

**Folds.** With text, the fold check of each group and state sub-group answers "open", without writes to the stored fold sets. Clearing the text needs no restore.

**Ladder.** The field is a rung of the present select ladder. The rung above it is the project filter when it shows, else the team or space select.

**Ctrl+F.** A window capture listener in each panel, gated as the present list keys are, plus the DOM zone of the event target. Settings uses the same pattern (`src/components/settings/SettingsPanel.tsx:3156`).

## Verified codebase facts

- Linear pipeline and its fold context: `src/components/linear/LinearPanel.tsx:427-520`. List keys: `:682`. Select ladder: `:822`. The empty list text: `visibleCount === 0`.
- ClickUp list keys and ladder: `src/components/clickup/ClickUpPanel.tsx:447-616`.
- `inField` already keeps the bare letters and arrows out of text fields in both list listeners.
- `RightPanel` leaves the scroll keys to text fields: `src/components/layout/RightPanel.tsx` `handlePanelKeyDown`.
- `focusIfPanelZone` is the way back to the list: `src/lib/panelFocus.ts:9`.
- WebKitGTK can deliver key events without `code` to a focused field: compare `e.key` for `Escape`, `Enter` and arrows inside the field (`LinearPanel.tsx` `onStateListKeyDown`).

## Edge cases

| Case | Behaviour |
|---|---|
| Only spaces | no search |
| IME composition | `Enter` and arrows during composition stay with the IME |
| The row under the cursor is filtered out | the first row gets the cursor on `ArrowDown` |
| A sync brings new issues while there is text | the search applies to them |
| Loading or no key | the field shows with the list, not with the setup screens |
