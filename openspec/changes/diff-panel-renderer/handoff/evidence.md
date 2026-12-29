---
type: evidence
feature: diff-panel-renderer
---

# Evidence — diff-panel-renderer

> Append-only, one file per change. One section per task group or session. Never paste secret values: `file:line` + credential type only.

## DOM contract (2026-12-28, settled by the orchestrator before Red)

Tests and Builder share these names. They carry no style of their own.

| What | Contract |
|---|---|
| List scroller | `[data-diff-scroller]`; tests set `scrollTop` and dispatch `scroll` |
| Content box inside the scroller | `[data-diff-content]`, inline `style.height` = total height in px (computed or measured heights) |
| Item (block or note) | `[data-diff-item="<key>"]`, key as in plan.md "Pinned items"; `diffMetrics.itemHeight` and `observe` receive this element |
| Row | `[data-diff-row="separator"]` or `[data-diff-row="line"]`; a mounted row count is the count of `[data-diff-row]` |
| Separator | also `data-chunk="<index in the shown diff>"`, `data-active="true"` or `"false"` |
| Code of a line | `[data-diff-code="unified"]`, `"old"` or `"new"`; its `textContent` is the line. The sign element is its previous sibling |
| Line numbers | `data-old` and `data-new` on the element that shows them, drawn by `::before` |
| No final newline | `data-no-newline` on the code element, text drawn by a pseudo-element |
| Chunk counter | text `N/M`, as today |
| Split copy side | `data-copy-side="old"` or `"new"` on `[data-diff-content]`, set by `mousedown` and `selectionchange` |
| Metrics and render probe | `diffMetrics`, `diffProbe` of `src/components/diff/diffMetrics.ts` (created with this section); replaced with `vi.spyOn` |

The diff counts as painted when `[data-diff-row]` exists. In happy-dom `scrollTop` is a plain number, so the component clamps its own targets.

## Baseline (2026-12-28, 89cebc2b)

```
$ npx tsc --noEmit                                   exit 0
$ npx vitest run --shard=1/3, 2/3, 3/3 (in parallel) exit 0, 0, 0
  Test Files 165 + 165 + 164 passed; Tests 1314 + 1334 + 1211 = 3859 passed
```

No failure before the change.

## Groups 1 to 3 — Red (2026-12-28)

`npx vitest run src/components/diff`: 7 failed, 1 passed (8). Five fail on "mounted [data-diff-row]: expected 0 to be greater than 0", "Keys move between chunks" on `scrollTop` 416, "Collapse from the middle of a huge chunk" on the missing `[data-diff-scroller]` (it times out at the default limit, because the old panel mounts 20,000 rows).

"Only the full view answers while it is open" passes before the change: the gating already works. It stays as a regression guard.

Ruling (task 2.4, orchestrator): the filler guard of `src/styles/panelTextScale.test.tsx`, locked by `adjustable-text-size`, asked for a literal filler class in `DiffView.tsx`. Split cells now stretch, so the guard asks that `DiffRow.tsx` sets no fixed height. New hash in both `.red-tests`.

## UI brief

- Product: developer tool, desktop webview (WebKitGTK), dense. No new visual style in groups 1 to 3: today's colours, sizes and `text-[10px]`/`text-[11px]` classes; the new look is groups 9 to 12.
- Controls: none added. The separator keeps its click target; the keyboard path stays `j`/`k`, arrows and `Space` through `event.code`.
- Feedback: chunk moves are instant and come from the height table; a scroll commits the new rows with `flushSync` before paint.
- Platform: no `overflow-anchor` in WebKitGTK, so the top line is restored by hand; no `position` per row; only separators and notes are sticky (horizontally).

## Groups 1 to 3 — Green (2026-12-28)

```
$ npx tsc --noEmit
(no output, exit 0)
$ npx vitest run src/components/diff/diffRows.test.tsx src/components/diff/diffKeys.test.tsx src/styles/panelTextScale.test.tsx
 Test Files  3 passed (3)
      Tests  18 passed (18)
$ npx vitest run src/components/diff src/components/git src/components/plan src/components/zen src/lib src/styles --maxWorkers=4 --exclude '**/diff{Copy,Refresh,Resize}.test.tsx'
 Test Files  195 passed (195)
      Tests  1767 passed (1767)
```

The excluded files are the Red tests of later groups, written while this run was in progress. `npx vite build` passes and the compiled CSS holds the `attr(data-old)`, `attr(data-new)` and no-newline pseudo-element rules.

Not verified here (no layout in happy-dom): the inline diff of the Files list scrolling inside its 16rem box, and horizontal scroll of long lines. Both are in the walk of task 13.5.

## Groups 1 to 3 — gates by the orchestrator (2026-12-28)

```
$ npx tsc --noEmit                                         exit 0
$ npx vitest run --shard=1/3, 2/3, 3/3 (groups 4 to 6 excluded, still Red)
  Test Files 166 + 165 + 165 passed; Tests 1315 + 1338 + 1214 = 3867 passed
$ npx vite build                                           exit 0
$ work-gates.sh 89cebc2b diff-panel-renderer
  5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, B5 security SKIP, 2 Red locks PASS (4 files)
```

No Rust file changed, so the cargo gates were not run.

## Groups 4 to 6 — Red (2026-12-28)

On 5b35bcbf, `npx vitest run` of diffRefresh, diffResize and diffCopy: 23 failed, 3 passed (26), all on behaviour. The three that pass ("Loading, refresh and error", "empty diff", "A live text size change") are regression guards. "Two chunks merge" has one more chunk in front, because a plain reset would also pass the literal scenario. "Only the view that answers the keys answers a copy" covers a requirement sentence without a scenario.

## Groups 4 to 6 — Green (2026-12-29)

```
$ npx tsc --noEmit                                         exit 0
$ npx vitest run src/components/diff src/components/git src/components/plan src/components/zen src/lib src/styles --maxWorkers=2
 Test Files  199 passed (199)
      Tests  1800 passed (1800)
$ npx vite build                                           built; the data-copy-side ::selection rule is in the compiled CSS
$ git hash-object of every file in .red-tests              8 of 8 match
```

Choices beyond the plan text:

- `diffMetrics.itemHeight` reads the computed height instead of the bounding rect, which a transform would scale.
- Only the items of the selection ends are pinned. The focused item and the open draft belong to task 8.4.

Not verified (happy-dom has no layout or native selection gestures): the real character width and row heights in split, the measured-height correction while scrolling, the `::selection` side highlight, drag-scroll and triple click in WebKitGTK, and the clipboard write on Wayland. All are in the walk of task 13.5.

## Groups 4 to 6 — review and gates by the orchestrator (2026-12-29)

- Ruling: the locked `diffRefresh.test.tsx` looked for "lines hidden" on a chunk of one line, which forced "1 lines hidden". The test now accepts the singular; new hash in `.red-tests`. No other assertion changed.
- Accepted: when another file opens, the old rows stay until its diff arrives, as before this change (the read is a local git call).

```
$ npx tsc --noEmit                                       exit 0
$ npx vitest run --shard=1/3, 2/3, 3/3 --maxWorkers=2    exit 0, 0, 0
  Test Files 166 + 167 + 167 passed; Tests 1227 + 1345 + 1335 = 3907 passed
$ npx vite build                                         exit 0
```

After the ruling: `npx vitest run src/components/diff` and `tsc` again, both green. No Rust file changed.
