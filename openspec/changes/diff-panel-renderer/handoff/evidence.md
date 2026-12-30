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

## Groups 7 to 12 — Red tests (2026-12-29)

17 tests, 17 fail for the missing behaviour: the PR viewer mounts no `[data-diff-row]`, there is no `Copy diff` button, no marks, no syntax spans, no header bar, no `--diff-*` variables and no guide rows from the new list. All hashes are in `.red-tests`.

Names fixed for the implementation of groups 9 to 12:

- `[data-diff-word]` on each marked word.
- `[data-syntax="<keyword|string|number|comment|type|function|property|tag|operator|meta>"]` on each coloured span.
- `[data-diff-bar]` with 5 children `[data-segment="add|remove|none"]`, and `[data-diff-folder]`, in the header.
- `--diff-syntax-<token>`, `--diff-add`, `--diff-del`, and `--diff-{add,del}-{row,gutter,word}` as `color-mix(in srgb, var(--diff-add|--diff-del) N%, transparent)`.

## Groups 7 and 8 — implementation (2026-12-29)

```
$ npx tsc --noEmit                                       exit 0
$ npx vitest run src/components/diff src/components/git src/components/plan src/lib src/styles src/test --maxWorkers=3
  Test Files  5 failed | 202 passed (207); Tests  7 failed | 1811 passed (1818)
  Failed, all Red tests of groups 9 to 12: diffHeader (1), diffWordMarks (1), diffColours (3), prGuideRows (1), diffContrast (1)
$ npx vite build                                         built
$ git hash-object of every file in .red-tests            17 of 17 match
```

Choices beyond the plan text:

- The chevron of a separator is a button when the list gets `onToggleCollapse`; the separator slot holds only the note mark.
- `DiffNote.pinned` marks the note with the open draft. `DiffRows` knows nothing else about notes.
- `CopyDiffButton` lives in `src/components/diff/DiffHeader.tsx` and both headers use it.
- `typedLines` of `src/lib/prGuide.ts` ignores a trailing CR: the Diff view strips it and the guide chunks do not, so `Open in Diff` would miss on CRLF files.
- `prBranchSession.test.tsx` asserted that no `collapsed` text shows. That marker no longer exists, so it now asserts that no `lines hidden` shows.
- The draft field reads `event.code`.

Not verified (happy-dom has no layout): the "fully in view" check of `a` against a real measured note, focus and caret while the list scrolls, and `Esc` and `Ctrl+Enter` by `event.code` in WebKitGTK. All are in the walk of task 13.5.

## Groups 9 to 12 — implementation (2026-12-29)

```
$ npx tsc --noEmit                                       exit 0
$ npx vitest run src/components/diff src/components/git src/components/plan src/lib src/styles src/test --maxWorkers=3
  Test Files  207 passed (207); Tests  1818 passed (1818)
$ npx vite build                                         built
$ git hash-object of every file in .red-tests            17 of 17 match
```

`npx vitest run src/components/diff` passed 6 more times in a row (49 of 49 each).

Choices beyond the plan text:

- Word marks are made after the first paint, in the same queue as the colours and ahead of them. With marks at first paint, the locked `prDiffView.test.tsx` ("Collapsed chunks survive a file round trip") fails, because it finds a whole line by its text. That lookup still runs before the marks arrive only because it is the first thing after the refresh.
- Each mounted line asks for its own marks and colours (`DiffCode`), so the Guide view needs no extra wiring and no block renders again when they arrive.
- A request that nobody holds is dropped when the queue reaches it, not at release, so a commit that swaps rows does not restart a shared parse.
- The active separator keeps `--foreground` for its title: `--primary` text is unreadable in `v12-mono-vampire`. The bar, border and tint use `--primary`.
- The Guide chunk header keeps its old look; only its lines use the new rows.

Parse cost measured once in Node on 2,000 lines: TSX 83 ms in steps of at most 5 ms, then one unsliced `highlightTree` of 12 ms. A segment with syntax errors is parsed up to 5 times, so its colours can take about a second to show.

Not verified (happy-dom has no layout or paint): every colour, pattern and bar on screen (task 9.3), that marks and colours appear after the first paint in WebKitGTK, scroll smoothness while a large file is coloured, and a selection made while a line is still being coloured. All belong to tasks 9.3, 13.4 and 13.5.

## Review fixes for groups 9 to 12 (2026-12-29)

New file `src/components/diff/diffRefreshKeeps.test.tsx` (`diffRefresh.test.tsx` exists and is locked). The 7 tests failed before the fixes.

```
$ npx tsc --noEmit                                       exit 0
$ npx vitest run src/components/diff src/components/git src/components/plan src/lib --maxWorkers=3
  Test Files  209 passed (209); Tests  1836 passed (1836)
$ npx vitest run diffRefreshKeeps (6 runs)               7 of 7 each
$ git hash-object of every file in .red-tests            all match
$ npx vitest run prDiffView (10 runs)                    3 runs with 1 failure
```

The failure is "Collapsed chunks survive a file round trip": `findByText("later new")` finds nothing when the word mark is applied before the lookup. It depends on timing only.

- A read with the same text keeps the model; a changed one keeps the chunks that did not change (`src/lib/diffReuse.ts`). A chunk that only moved takes its colours and marks to its new lines.
- A line that holds an end of the selection is not decorated until the selection leaves it; a caret holds it only while the button is down.
- A failed highlight job stays registered for its chunk, so it is not parsed again.
- The list commits after every programmatic scroll, and measured heights are dropped when the character width changes.

- Ruling (orchestrator, 2026-12-29): the locked `src/components/diff/prDiffView.test.tsx` found the refreshed line with `findByText("later new")`, which fails once a word mark splits the line into spans. The scenario is about the text of the line, so it now asserts `await waitFor(() => expect(lineTexts()).toContain("later new"))`. Old hash `216b9769d0ddeec083e234aa43de08dc9b43aaa4`, new hash `47c0b24fae7403c68815ceb702290eda30635a97`. No other assertion changed.

The ruling left the `screen` import unused in `prDiffView.test.tsx`; removed, hash 47c0b24f to 53b9f8b3.

## Fixes from the deb11 walk (2026-12-29)

New file `src/components/diff/diffWalk.test.tsx`: 6 of 8 tests failed before the fixes (the other 2 guard the refresh scroll and select-all).

```
$ npx vitest run src/components/diff src/components/git src/components/plan src/components/zen src/lib --maxWorkers=3
  Test Files  5 failed | 211 passed (216); Tests  41 failed | 1851 passed (1892)
```

All 41 failures are in the `prGuide{Auto,Description,NoWait,Sections,Translate}` Red tests of another change, and the one `tsc` error is in `src/test/prGuideWorld.tsx` of the same change.

- Decision (orchestrator): an end outside the list counts as the edge of what is on screen at the copy. It replaces "an end outside the list is the list end". Both ends outside still means the whole diff, so `Ctrl+A` copies all. No locked test changed.
- Header: the PR header already wraps (`flex-wrap`, added after the walked build), so nothing is pushed out of view.
- Header layout checked in headless Chromium with the built CSS, not in WebKitGTK: at 260, 390, 520 and 900 px the file name is whole, the folders are cut first and no button leaves the header.

## Fix from the deb12 walk (2026-12-29)

A drag from the list to the status bar left the rows without highlight and highlighted the status bar words; the copy was right.

- Cause: with the selection's end held on a node outside the list, WebKit does not paint the rows that mount while it autoscrolls. The anchor stays in the document.
- Rejected: `user-select: none` outside the list during the drag. WebKit then puts the end on the content element, and the copy became the whole file with no highlight.
- Red: the new drag test in `diffWalk.test.tsx` failed (`expected undefined to be 'line 39'`); 9 passed.
- Green: `tsc` exit 0; `npx vitest run --maxWorkers=3 diff Diff git plan zen lib` 1997 passed, 1 failed ("a renamed file of the Files list names its old path", work in progress of another change).
- WebKitGTK 4.0 page in the windowless sandbox, real `DiffRows` between a header and a footer: drag down to the footer and up to the header (rows highlighted through the autoscroll, footer and header clean), drag out and back, split, Shift+click, Ctrl+A (still the whole page, copy gives the whole file), triple click on the last row of a block (unchanged).

## 13.4 Performance (2026-12-29)

The real `DiffView` in a production build of the page, in a WebKitGTK 2.50.4 window of 720x800 inside the windowless sandbox (software rendering), with colours and word marks. It is not the packaged app: its backend and its other panels are not part of the measure. 3 runs per case, load 1.6 to 3.7. Median (worst), in ms.

| Lines | Chunks | Mode | First paint | `j` | `Space` | Worst scroll frame |
|---|---|---|---|---|---|---|
| 5,000 | many | unified | 94 (98) | 58 (58) | 32 (41) | 30 |
| 5,000 | many | split | 122 (125) | 72 (73) | 48 (51) | 38 |
| 5,000 | one | unified | 89 (97) | 33 (33) | 64 (64) | 31 |
| 5,000 | one | split | 91 (98) | 33 (33) | 47 (49) | 18 |
| 20,000 | many | unified | 118 (125) | 54 (56) | 40 (45) | 25 |
| 20,000 | many | split | 147 (153) | 51 (61) | 48 (49) | 37 |
| 20,000 | one | unified | 107 (114) | 33 (34) | 64 (64) | 37 |
| 20,000 | one | split | 121 (131) | 33 (34) | 49 (63) | 33 |

No blank frame in 150 scroll steps per run, checked at three heights. The first run, before `columnsOf` had its fast path, gave 274 ms for 20,000 lines in split with many chunks at load 4.4 to 4.9.

## Gates of the final tree (2026-12-29)

`work-gates.sh 89cebc2b^ diff-panel-renderer`, on `8ce9c2e6`. The range also holds the other changes of the batch.

| Gate | Result | Detail |
|------|--------|--------|
| 1-3. Project gates | PASS | cargo test 5542, clippy and fmt clean, vitest 4201, tsc and vite build clean |
| 5. Deps | WARN | this change adds no dependency; the lockfile changed in other changes of the range (`cargo audit`: 6 vulnerabilities, 10 warnings, not compared with the base) |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | the script asks for it because of the other changes in the range; this one adds no command, permission or stored data. Round 2 covered its new code, nothing open |
| 2. Red locks | PASS | 17 locked file(s), 0 edited by a later change |

## Rename header without room (2026-12-29)

A walk found that the old name of a rename vanished from a narrow header. It now keeps up to 6 characters of width. Sandbox walk of the packaged app: at the default width and at about 250 px the start of the old name stays and nothing covers the buttons; a short rename shows whole in a wide panel. A line with U+3164, U+2028 and U+200B keeps its height and copies whole (inline diff of Git > Files).
