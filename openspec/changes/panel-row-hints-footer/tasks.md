## 1. Row actions on hover only

- [ ] 1.1 Test (Red): vitest for `src/lib/panelRowClasses.ts`: `ROW_ACTIONS_CLASS` contains `group-hover:flex` and no `nav-selected` variant; `CLICKUP_LIST_NAME_CLASS` has no `nav-selected` variant (scenarios "Keyboard cursor hides the row actions" in both specs, "Hover still shows the row actions").
- [x] 1.2 Add `src/lib/panelRowClasses.ts`, use it in `LinearPanel.tsx` and `ClickUpPanel.tsx`, rewrite the two stale WHY comments.

## 2. Fixed hints footer

- [ ] 2.1 Test (Red): vitest for `src/lib/linearVerbs.ts`, `src/lib/clickupVerbs.ts`, `src/lib/linearHints.ts`, `src/lib/clickupHints.ts`: each hint list equals the nav keys plus the verb map's keys in order (Linear without `O`); every verb `code` in the map is `Key<letter>` for its `key` (scenario "Footer keys match the handlers").
- [x] 2.2 Add the verb maps and make `LinearTaskDetail.tsx` / `ClickUpTaskDetail.tsx` derive `VERB_KEYS` from them.
- [x] 2.3 Add the hint lists and render the footer in both panels after the scroll container, shown when `!isLoading && visibleCount > 0`, with `hintWidthBand` modes (scenario "Footer stays while the list scrolls").
- [x] 2.4 Add both panels to the `HintBar` consumers in `docs/design.md`.

## 3. Verification

- [ ] 3.1 `npx tsc --noEmit && pnpm test`
- [ ] 3.2 The /work gates script: `work-gates.sh main panel-row-hints-footer`
- [ ] 3.3 Manual (walk): in the Linear panel, moving with ↑/↓ shows no icons on the selected row; hovering a row shows them; the footer stays while scrolling.
- [ ] 3.4 Manual (walk): the same three checks in the ClickUp panel, plus the list name stays on the selected row.
