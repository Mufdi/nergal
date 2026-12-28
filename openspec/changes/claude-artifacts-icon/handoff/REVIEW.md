---
type: review
feature: claude-artifacts-icon
reviewer: adversarial
reviewed_at: 2026-12-28T01:55:00-03:00
verdict: PASS_WITH_NOTES
---

# Review — claude-artifacts-icon

## Diff scope

- Files changed: 7 modified under `src/` and 2 new (`ClaudeIcon.tsx`, `listScroll.test.tsx`) · LOC: +75 / -12, plus 107 lines in the new files.
- Includes the fixes without a change in `ProjectPickerModal.tsx`, `MergeModal.tsx` and `AgentPickerModal.tsx`.
- Method: reading only. No test was run and nothing was rendered, so the layout conclusions come from the CSS rules.

## Important

None.

## Nits

1. [Nit] `src/components/session/MergeModal.tsx:129` — No component renders `MergeModal`. Its only import in `src/` is the new test (`listScroll.test.tsx:14`). The scroll fix therefore changes nothing for the user, and the new test covers unused code. → Do not report it as a fix the user can see or put it in the walk. Drop this line and its test, and decide separately whether to delete the component.
2. [Nit] `src/components/session/AgentPickerModal.tsx:393` — The session name now sets the width of the whole form. The title is the only child whose width can grow with user text, and the maximum is the window width minus 2rem. The new-session flow sets no length limit on the name (`useSidebarController.ts:276`). A long name used to leave empty space beside a 28rem form; now the agent cards and the inputs stretch with it, up to almost the full window. → Give the dialog a lower maximum, for example `!max-w-[min(40rem,calc(100%-2rem))]`, and let the title wrap with `break-words`. That also covers a long name without spaces, which can overflow the dialog at any maximum.

## Compliance

- [x] Button name and mark — `src/components/layout/TopBar.tsx:217`. The accessible name and the tooltip both read `btn.label` (lines 835 and 842).
- [x] Mark in the panel tab — `src/components/ui/TabBar.tsx:57`, also used by the overflow menu.
- [x] Mark in the empty state — `src/components/artifacts/ArtifactsPanel.tsx:68`.
- [x] No other right panel uses the mark — `ClaudeIcon` has only those three uses. `SessionRow` and `AgentPickerModal` use a separate image for the agent, which is not a panel icon.
- [x] Each right panel has its own icon — the test enables all 12 panels and compares the icon markup.
- [x] Palette action, panel title and onboarding item keep their names, as the non-goals state.
- [.] The second tooltip "Claude" from the SVG title (`BrandIcon.tsx:33`) needs the walk in task 2.3. The tab has the same title element, so hold the pointer on the tab too.

## Checked with no finding

- `ClaudeIcon` follows the pattern of the Linear and Obsidian icons, and the installed `simple-icons` package exports the mark.
- No use of the old window icon remains in `src/`.
- Agent picker width: `w-0 min-w-full` keeps the form out of the calculation of the dialog width and then fills it. The title or the key hints set the width, with a minimum of 30rem or the window width minus 2rem. On a narrow window the minimum and maximum are equal, so they do not conflict. A row with many agents still scrolls inside the form.
- Text size: the minimum is in `rem`. The panel text scale applies only inside `data-text-scope="panel"`, and this dialog is rendered in a portal outside it.
- Project picker: the scroll waits one frame for the rows, cancels the pending frame, and covers opening, wrapping at both ends and a preselected project.
- The inline ref in `MergeModal` and the effect in `ProjectPickerModal` are both existing patterns in the repository.

## Harness entropy check

- Speculative abstractions? No · WHAT-comments? None; the two new comments explain a reason · New deps? No, `simple-icons` was already used.
- All boxes in `tasks.md` are still open, 1.1 to 1.3 included, although their code is present.

## Verdict

PASS_WITH_NOTES — 0 Important and 2 Nits. The icon and the name match the spec in the three places. The project picker fix is correct. The merge dialog fix is harmless but has no effect, because nothing opens that dialog. The agent picker fills its width as intended, and only a very long session name gives a poor result.
