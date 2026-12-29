## 1. Matching

- [x] 1.1 Test (Red), `src/lib/trackerSearch.test.ts`: "Words match in any order without accents"
- [x] 1.2 `src/lib/trackerSearch.ts`

## 2. Linear panel

- [x] 2.1 Test (Red), `src/components/linear/linearSearch.test.tsx`: "Words match in any order without accents", "A match in a folded group shows", "A matching sub-issue shows on its own", "No match", "Vault issues are searched while they show"
- [x] 2.2 Test (Red), same file: "Ctrl+F only answers in the panel", "The arrows pass through the search", "Enter opens the first match", "Escape clears and then leaves"
- [x] 2.3 `src/components/tracker/TrackerSearchField.tsx` and `src/components/linear/LinearPanel.tsx`

## 3. ClickUp panel

- [x] 3.1 Test (Red), `src/components/clickup/clickupSearch.test.tsx`: the scenarios of the ClickUp spec
- [x] 3.2 `src/components/clickup/ClickUpPanel.tsx`

## 4. Docs

- [x] 4.1 `docs/shortcuts.md` (panel exceptions) and `docs/patterns.md` (the ladder of the two panels), and the key in the hint footer of both panels

## 5. Verification

- [x] 5.0 Test (Red) and fix: "Up on the team filter stays in the Linear panel" (found in the walk)
- [x] 5.1 `npx tsc --noEmit` and `npx vitest run`
- [x] 5.2 Walk in the sandbox with a fake Linear: `Ctrl+F`, the ladder, `Enter`, `Escape`, a folded group
