# Red notes: frontend of pr-review-guide

Files: `src/components/git/prGuideView{,Keys,Runs}.test.tsx`, harness `src/test/prGuideWorld.tsx`, fake Tauri boundary `src/test/prGuideTauri.ts`. No production stubs.

## Tauri boundary

- `generate_pr_guide` args: `{ requestId, workspaceId, prNumber }`. `cancel_pr_guide` args: `{ requestId }`, the same id.
- Result: `{ head, diff, sections: [{ title, explanation, chunks: number[] }], partly_read: number[], not_read: number[] }`. Chunk numbers are those of D3. The frontend drops unknown, repeated and not-read numbers; non-numbers never reach it.
- Rejection: `{ code, message? }` with the codes of the plan. A cancelled run rejects with `cancelled`.
- The list row carries `head_ref_oid`.

## View contract

- View strip: buttons `Diff` and `Guide` with `aria-pressed`.
- Section: an element with role `region` and `aria-label` equal to the title, in guide order, `Other changes` included. Its title is a button whose accessible name starts with the title; only the open one has `aria-expanded="true"`. The header of a closed section shows its file names and `+n` / `-n`.
- No other `region` in the Guide view.
- Chunk: role `group`, `aria-label="Chunk n"` (n = number in the diff), `aria-current="true"` on the active one only. It holds its lines (the shared row: sign, then content), the button `Open in Diff`, the read mark, and `n lines` when collapsed.
- A file name shows before the lines of its first chunk in the section.
- Buttons: `Write guide` (the name may go on), `Cancel`, `Update guide`, `Open Settings`, `Previous chunks`, `Next chunks`. Running state: role `status`.
- `Open Settings` sets `settingsSectionRequestAtom` to `mcp` and `settingsOpenAtom` to true.
- Hint bar: `j k` hunk, `g` with `guide` or `diff`, `Ctrl+←/→` with `file` or `section`.
- Focus after `Cancel`: inside the viewer's `[data-scrollable]` container.

## Import order

The test files load `@/test/prGuideWorld` before any store. Loading a store first leaves a registry shortcut without `keys` in the test module graph, and every key press then throws in `parseKeys`.

## Only a walk can prove

Scroll to the active chunk, the fit in a narrow panel and in the full view, sticky or clipped notices, `event.code` of `G` under WebKitGTK, focus rings, and the cost of large pages.

## Not covered here

"Cancel stops the run" and the other backend scenarios belong to groups 2 and 3; only the words the view shows per code are tested here.
