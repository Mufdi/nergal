## ADDED Requirements

### Requirement: Large diffs mount a bounded number of rows

A diff view SHALL mount only the rows near the visible area. A row is a chunk separator or a diff line (a line pair in split). In a visible area 720 px high at text size 100, with no selection, focus or draft inside the diff, at most 160 rows SHALL be mounted. Each block of rows held for a selection, focus or draft MAY add at most 50 rows.

#### Scenario: A very large diff mounts few rows

- **GIVEN** a diff panel 720 px high with one new file of 20,000 lines
- **WHEN** the panel shows it at scroll 0, then at scroll 180,000, then at the end
- **THEN** each time at most 160 rows are mounted
- **AND** the total scroll height is 360,028 px
- **AND** the line `20000` is mounted at the end

#### Scenario: A chunk key renders no other block again

- **GIVEN** a diff with 20 chunks of 10 lines each in a panel 720 px high at scroll 0
- **WHEN** the user presses `j`
- **THEN** the second separator is active at scroll 208
- **AND** the rows of chunks 3, 4 and 5 render 0 more times

#### Scenario: A view that grows with its content stays bounded

- **GIVEN** a window 720 px high and an inline diff whose own area reports the full 360,028 px of a 20,000 line file
- **WHEN** it opens
- **THEN** at most 160 rows are mounted

### Requirement: Chunk keys, collapse and file keys keep their meaning

`j`, `k`, `ArrowDown` and `ArrowUp` SHALL move the active chunk. `Space` SHALL collapse or expand it. `Ctrl+←` and `Ctrl+→` SHALL change the file. A key press SHALL act in only one diff view: the full view while it is open. The diff panel SHALL place the active separator at the top of the view. The PR Diff view SHALL centre it. The move SHALL be immediate, without animation.

#### Scenario: Keys move between chunks

- **GIVEN** a diff with 20 chunks of 10 lines each in a diff panel 720 px high
- **WHEN** the user presses `j`, `j`, `k`, `ArrowDown`
- **THEN** the chunk counter reads `2/20`, `3/20`, `2/20`, `3/20`
- **AND** the scroll ends at 416

#### Scenario: The PR view centres the chunk

- **GIVEN** the PR Diff view 720 px high on a file with 20 chunks of 10 lines
- **WHEN** the user presses `j` four times
- **THEN** the fifth separator is active and the scroll is 486

#### Scenario: Only the full view answers while it is open

- **GIVEN** a diff with 3 chunks in the panel, and the full view open on the same file
- **WHEN** the user presses `j` once, then `Ctrl+→`
- **THEN** the full view counter reads `2/3` and the panel counter reads `1/3`
- **AND** the full view shows the next file and the panel keeps its file

### Requirement: A held chunk key does not fall behind

While `j`, `k` or an arrow is held, the chunk counter SHALL follow every repeat, and the view MAY skip chunks that it has no time to draw. The release SHALL show the active chunk at once. A single press SHALL always draw its chunk. Chunks near the active one SHALL get their colours before they show, first in the direction of the walk.

#### Scenario: The release shows the active chunk

- **GIVEN** a diff with 80 chunks and the first one active
- **WHEN** `ArrowDown` repeats 20 times faster than the chunks can be drawn, and is then released
- **THEN** the counter reads 21/80 and chunk 21 is on screen, with no further movement

### Requirement: A huge chunk collapses and expands without a stall

A collapsed chunk SHALL show only its separator, with the count of hidden lines. When a collapse removes the lines at the top of the view, the separator of that chunk SHALL stay at the top.

#### Scenario: Collapse from the middle of a huge chunk

- **GIVEN** a chunk of 20,000 lines followed by a chunk of 5 lines, at scroll 180,000
- **WHEN** the user presses `Space`
- **THEN** the scroll is 0, the first separator reads `20000 lines hidden`, and the 5 lines of the second chunk show
- **AND** a second `Space` shows the lines again with at most 160 rows mounted

### Requirement: Copying gives code only

Copying a selection that touches diff lines SHALL give the text of every line between its two ends, mounted or not, joined by line breaks. It SHALL hold no line number, sign, separator or annotation text. Lines of a collapsed chunk SHALL NOT be copied by a selection; `Copy diff` includes them. A selection that touches no code SHALL copy as usual. Only the diff view that answers the keys SHALL answer a copy.

#### Scenario: A selection across changed lines

- **GIVEN** a unified diff with the lines `const a = 1;` (context), `const b = 2;` (removed), `const b = 3;` (added)
- **WHEN** the user selects from character 6 of the first line to character 7 of the last line and copies
- **THEN** the clipboard holds `a = 1;`, `const b = 2;` and `const b` on three lines

#### Scenario: A selection longer than the view

- **GIVEN** a new file of 20,000 lines, where line n reads `line n`
- **WHEN** the user selects from the start of line 5, scrolls to line 3000, extends to its end and copies
- **THEN** the clipboard holds 2,996 lines, from `line 5` to `line 3000`

#### Scenario: A collapsed chunk inside a selection

- **GIVEN** three chunks with the lines `a`, `b`, `c`, with the second chunk collapsed
- **WHEN** the user selects from the start of `a` to the end of `c` and copies
- **THEN** the clipboard holds `a` and `c` on two lines

### Requirement: The ends and the side of a copied selection

In split the clipboard SHALL hold only one side: that of the cell where the selection starts, or else the new side (right). The highlight SHALL show the same side. A row without that side SHALL add nothing. An end inside the code of that side counts at its character. Any other end counts by its place: before that code it is the start of the row, after it the end of the row. When one end lies outside the diff, it counts as the edge of what is on screen at the copy: the last row that shows when it lies after the diff, and the first one when it lies before. It SHALL NOT pass the other end. A selection with both ends outside the diff, around all of it, counts as the whole diff. An end inside the diff counts in full, also when it is scrolled away. While a drag that began in the diff is outside it, its end SHALL stay on that edge row and follow the scroll, so the highlight shows what will be copied and nothing outside the diff is highlighted by it.

#### Scenario: Split copies one side

- **GIVEN** a split diff with the context line `x`, the pair `old value` (left) and `new` (right), and the added line `extra line` (right only)
- **WHEN** the user drags from the start of `x` to the end of `new`, starting on the left, and copies
- **THEN** the clipboard holds `x` and `old value` on two lines
- **AND** a drag from the start of the left `x` to the end of `extra line` gives the same two lines
- **AND** a drag from the start of the right `x` to the end of `extra line` gives `x`, `new`, `extra line`
- **AND** a drag upward from the end of `new` to the start of the left `x` gives `x` and `new`

#### Scenario: A drag from the separator copies the new side

- **GIVEN** a split diff just opened, with the context line `x` and the pair `old value` / `new`
- **WHEN** the user drags from the separator to the end of the pair row and copies
- **THEN** the clipboard holds `x` and `new` on two lines
- **AND** only the right side is highlighted

#### Scenario: A selection that ends outside the code

- **GIVEN** a chunk of 3,000 lines `line n`, followed by a chunk with the line `tail`
- **WHEN** the user selects from the start of line 5 to the second separator and copies
- **THEN** the clipboard holds the 2,996 lines from `line 5` to `line 3000`
- **AND** with the end of the diff on screen, a selection from the start of line 5 to a point after the diff gives 2,997 lines, ending with `tail`

#### Scenario: A drag that leaves the diff keeps its end on the rows that show

- **GIVEN** a chunk of 3,000 lines `line n` in a view 720 px high at scroll 0, with 39 lines on screen
- **WHEN** a drag from the start of line 1 goes below the diff
- **THEN** the selection ends at the end of `line 39`
- **AND** after a scroll to 1,828 px with the button still down it ends at the end of `line 140`
- **AND** after the button is released a scroll to 3,628 px leaves it there, and copy gives lines 1 to 140

#### Scenario: A drag out of the view stops at the rows on screen

- **GIVEN** a chunk of 3,000 lines `line n` in a view 720 px high at scroll 0, with 39 lines on screen
- **WHEN** the user selects from the start of line 1 to a point after the diff and copies
- **THEN** the clipboard holds `line 1` to `line 39`
- **AND** after a scroll of 1,828 px the same selection gives `line 1` to `line 140`
- **AND** at that scroll, a selection from the end of line 120 to a point before the diff gives `line 101` to `line 120`
- **AND** a selection from a point before the diff to a point after it gives all 3,000 lines

### Requirement: Copy diff copies the diff of the shown file

The header of the diff panel, the full view and the PR Diff view SHALL offer a `Copy diff` button. It SHALL copy the unified diff text of every file section that has a shown chunk, with its headers and signs, including unmounted and collapsed lines. A shown file without chunks SHALL give its own section. In the view that answers the chunk keys, `Shift+C` SHALL press it, and `C` SHALL copy only the active chunk as a patch: the header of its file and its own lines. Neither SHALL act on a held key, with `Ctrl`, `Alt` or `Meta`, in a text field, after the leader key, or while the sidebar, the activity drawer or the Linear panel has the keys.

#### Scenario: Copy diff in the diff panel

- **GIVEN** a diff panel on a file whose diff text is 20,000 added lines, with its chunk collapsed
- **WHEN** the user presses `Copy diff`
- **THEN** the clipboard holds the diff text exactly as received

#### Scenario: The copy keys

- **GIVEN** a diff panel on `src/a.ts` with 3 chunks and the second one active
- **WHEN** the user presses `C`, then `Shift+C`
- **THEN** the clipboard first holds the header lines of `src/a.ts` and the second chunk only, then the diff text exactly as received

#### Scenario: The copy keys of another zone

- **GIVEN** the same diff panel, with the focus in the activity drawer or the sidebar
- **WHEN** the user presses `C`
- **THEN** no diff text goes to the clipboard

#### Scenario: Copy diff in the PR viewer

- **GIVEN** a PR diff with the files `a.ts` and `b.ts`, showing `b.ts`
- **WHEN** the user presses `Copy diff`
- **THEN** the clipboard starts with `diff --git a/b.ts b/b.ts` and holds no line of `a.ts`

#### Scenario: Copy diff covers a quoted file name

- **GIVEN** a PR diff with `a.ts` (chunks at old lines 1 and 20) followed by a file that git names `"b/caf\303\251.ts"` (one chunk at old line 1), so that the three chunks show under `a.ts`
- **WHEN** the user collapses the third chunk and presses `Copy diff`
- **THEN** only the third chunk is collapsed
- **AND** the clipboard holds both `diff --git` sections, in diff order

### Requirement: The diff and the file lists follow the working tree

The list of changed files and an open session diff SHALL follow every change of the working tree, also one that no edit tool made. They SHALL read git again when a tool of the agent ends, and at least every 10 seconds. A file that git stops listing SHALL leave the list; a file that git never listed, such as one outside the repository, SHALL stay. The diff of a commit SHALL NOT be read again. An untracked folder SHALL be listed as its files, or as one row per folder while there are more than 500 untracked files. The reads SHALL NOT take the lock of the git index. An open diff of a file without changes SHALL read "No changes". A nested repository SHALL NOT be in the list of changed files. No row SHALL have an empty name.

#### Scenario: A shell command changes and restores files

- **GIVEN** a session whose list holds `a.ts` and `b.ts`
- **WHEN** a shell command of the agent restores `a.ts` and creates `c.ts`
- **THEN** the list holds `b.ts` and `c.ts`

#### Scenario: The open diff follows a shell command

- **GIVEN** the open diff of `a.ts` shows the added line `one`
- **WHEN** a shell command of the agent ends and that line is now `two`
- **THEN** the diff shows `two`

#### Scenario: A file outside the repository stays

- **GIVEN** the agent wrote a plan outside the repository, so it is in the list
- **WHEN** git answers with `a.ts` only
- **THEN** the list holds the plan and `a.ts`

#### Scenario: Untracked folders and nested repositories

- **GIVEN** an untracked folder `notes` with `deep/b.md`, and an untracked folder `trees/one` that is a repository
- **WHEN** the changed files are read
- **THEN** the list holds `notes/deep/b.md` only

#### Scenario: Too many untracked files

- **GIVEN** an untracked folder `deps` with 501 files and a changed `a.ts`
- **WHEN** the changed files are read
- **THEN** the list holds `a.ts` and `deps/`

#### Scenario: A file goes back to its committed text

- **GIVEN** the open diff of `a.ts` shows one added line
- **WHEN** a shell command restores `a.ts`
- **THEN** the diff reads "No changes"

#### Scenario: The file picker while the list changes

- **GIVEN** the file picker lists `a`, `b`, `c` and `d` with `c` selected
- **WHEN** `a` leaves the list and the user presses `Enter`
- **THEN** `c` opens

### Requirement: A refresh keeps the place of the user

When the diff of the shown file is read again, the line nearest to the top of the view that is unique before and after SHALL keep its position. When no unique line survives, the scroll position SHALL stay. Inside one pull request a change of file SHALL keep the collapsed chunks of every file, also across a refresh, and SHALL show the file at its active chunk. Another pull request, and in the diff panel another file, commit or session, SHALL start at its first chunk, expanded, at scroll 0. Another file, in every view, SHALL start at the starts of its lines; a refresh of the same file SHALL keep the horizontal scroll.

#### Scenario: Lines added above keep the top line

- **GIVEN** a view 100 px high with 3 chunks of 8 distinct lines, starting at old lines 10, 100 and 200, with the second active at scroll 172
- **WHEN** a refresh adds 10 lines to the first chunk
- **THEN** the second chunk is still active and the scroll is 352

#### Scenario: The top line is deleted

- **GIVEN** a view 100 px high on a new file of 100 lines `line n`, with `line 50` at the top, scroll 910
- **WHEN** a refresh brings the file without `line 50`
- **THEN** the scroll is 892 and `line 51` is still 18 px below the top

#### Scenario: A repeated top line follows its own copy

- **GIVEN** a view 100 px high on a new file of 100 lines where lines 40 and 50 read `}` and all others differ, with line 50 at the top, scroll 910
- **WHEN** a refresh inserts 10 new distinct lines at the start of the file
- **THEN** the scroll is 1090, with the old line 50 at the top

#### Scenario: Another file starts at its line starts

- **GIVEN** a diff scrolled 300 px to the right, in the diff panel and in the PR Diff view
- **WHEN** another file opens
- **THEN** the horizontal scroll is 0
- **AND** a refresh of the same file keeps 300

#### Scenario: Another pull request starts fresh

- **GIVEN** the PR Diff view of PR 12 with its first chunk collapsed, scrolled down
- **WHEN** the viewer shows PR 15, whose first chunk has the same file name and old lines
- **THEN** that chunk is expanded and the scroll is 0

### Requirement: A refresh keeps the state of the chunks

A chunk of the new read continues an old chunk when both belong to the same file and cover common lines of the old version. The first chunk that continues the active chunk SHALL be active. A chunk SHALL be collapsed only when every chunk that it continues was collapsed. When no chunk continues the active one, the next chunk in the order of the diff SHALL become active, or else the last one.

#### Scenario: The active chunk disappears

- **GIVEN** the same view at scroll 172 with the second chunk active
- **WHEN** a refresh brings only the chunks at old lines 10 and 200
- **THEN** the counter reads `2/2`, the chunk at 200 is active and the scroll is 172

#### Scenario: Two chunks merge

- **GIVEN** a chunk over old lines 10 to 16, collapsed, and an active expanded chunk over old lines 20 to 26
- **WHEN** a refresh brings one chunk over old lines 10 to 26
- **THEN** that chunk is active and expanded

#### Scenario: A chunk splits

- **GIVEN** an active collapsed chunk over old lines 10 to 40
- **WHEN** a refresh brings chunks over old lines 10 to 16 and 34 to 40
- **THEN** both are collapsed, the first is active and the counter reads `1/2`

#### Scenario: A collapsed chunk stays collapsed and a late answer is dropped

- **GIVEN** a diff with 2 chunks, the first collapsed, and two refreshes in flight
- **WHEN** the second refresh answers first and then the first one answers
- **THEN** the view shows the lines of the second answer and the first chunk is still collapsed

#### Scenario: Collapsed chunks survive a file round trip

- **GIVEN** the PR Diff view of `a.ts` with its chunk collapsed, in a PR that also holds `b.ts`
- **WHEN** the user presses `Ctrl+→`, a refresh arrives, and the user presses `Ctrl+←`
- **THEN** the chunk of `a.ts` is still collapsed

### Requirement: PR annotations survive scrolling and refreshes

A chunk SHALL hold at most one annotation, shown below its separator, also while collapsed. Typed text, keyboard focus and caret of an open draft SHALL survive scrolling, chunk keys and a diff refresh that keeps the chunk. The height of an annotation SHALL count in the scroll height. Pressing `a` when the draft field is not fully in view SHALL bring the active separator to the top.

#### Scenario: A draft survives a long scroll

- **GIVEN** the PR Diff view with a chunk of 10 lines and a chunk of 2,000 lines, and a focused draft `use a Set` on the first chunk with the caret after `use`
- **WHEN** the user scrolls to 30,000 and back to 0
- **THEN** the same text field holds `use a Set`, keeps the focus and has the caret at position 3

#### Scenario: A saved annotation keeps its place in the height

- **GIVEN** a saved annotation 80 px high on a chunk of 10 lines, followed by a chunk of 2,000 lines
- **WHEN** the view scrolls to 30,000 and the annotation unmounts
- **THEN** the second separator starts 288 px from the top
- **AND** the total scroll height is 36,316 px

#### Scenario: Annotating a chunk that scrolled away

- **GIVEN** the PR Diff view on a chunk of 2,000 lines at scroll 30,000 with that chunk active
- **WHEN** the user presses `a`
- **THEN** the scroll is 0 and the draft text field has the focus

#### Scenario: A background refresh keeps the draft

- **GIVEN** a focused draft `keep me` on the first chunk of a PR diff
- **WHEN** a background refresh brings the same diff with one more chunk at the end
- **THEN** the same text field holds `keep me` and keeps the focus

#### Scenario: A focused annotation control stays mounted

- **GIVEN** a saved annotation on a chunk of 2,000 lines, with its `Delete annotation` button focused
- **WHEN** the view scrolls 30,000 px away
- **THEN** that button is still mounted and still has the focus

### Requirement: Size changes keep the top line

When the width of a split diff or the panel text size changes, the view SHALL recompute the row heights and keep the same line at the top. When an earlier row turns out to have another height than computed, the visible text SHALL not move.

#### Scenario: A wider split panel wraps less

- **GIVEN** a split chunk of 100 line pairs of 200 characters, each side fitting 44 characters, with old line 30 at the top
- **WHEN** the panel widens so that each side fits 94 characters
- **THEN** a row is 54 px high instead of 90 px
- **AND** old line 30 is still at the top, at scroll 1594 instead of 2638

#### Scenario: A live text size change

- **GIVEN** a unified chunk of 100 lines at text size 100 with line 31 at the top, scroll 568
- **WHEN** the panel text size changes to 150
- **THEN** a line is 27 px, the separator is 42 px and the scroll is 852 with line 31 at the top

#### Scenario: Wide characters and measured rows

- **GIVEN** a split diff with each side fitting 44 characters, a first chunk with one pair of 50 `漢` characters and a second chunk of 100 short lines
- **WHEN** it opens, scrolls to 100, and then the first chunk measures 100 px instead of 82
- **THEN** the total scroll height goes from 1,910 to 1,928
- **AND** the scroll goes from 100 to 118, so the top line does not move

### Requirement: Unusual diffs show a clear result

The view SHALL count a `\ No newline at end of file` marker as no line, and SHALL mark the line before it. A file without text chunks SHALL name its reason. When several apply, the first of binary, rename, new empty file, deleted empty file and mode change SHALL show. A CRLF line SHALL show without the carriage return. A rename SHALL show the old path before the new one.

#### Scenario: Missing final newline

- **GIVEN** a chunk `@@ -1,2 +1,2 @@` with context `a`, removed `b`, a marker, added `c`, a marker
- **WHEN** the diff shows in split
- **THEN** `b` at old line 2 and `c` at new line 2 share one row, each marked `No newline at end of file`
- **AND** the header reads `+1` and `-1`

#### Scenario: Diffs without text chunks

- **GIVEN** in turn an empty diff, a new binary file, a rename of `old.ts` to `new.ts` with a mode change, a new empty file, a deleted empty file and a mode change
- **WHEN** the diff panel shows each one
- **THEN** it reads `No changes`, `Binary file: no text diff`, `Renamed from old.ts to new.ts`, `Empty file added`, `Empty file deleted` and `File mode changed`

#### Scenario: CRLF, renames and very long lines

- **GIVEN** a diff that renames `old.ts` to `new.ts` and adds the lines `a` with CRLF and 100,000 characters `x`
- **WHEN** the diff shows
- **THEN** the header reads `old.ts → new.ts`, a copy of the first line is `a`, and the second line is one uncoloured row

### Requirement: Loading and errors stay as before

A first read SHALL show `Loading diff...`. A failed read SHALL show its error. A refresh SHALL keep the old rows until the new ones arrive.

#### Scenario: Loading, refresh and error

- **GIVEN** a diff read that has not answered
- **WHEN** it answers with a diff, then a refresh starts, then the refresh fails with `boom`
- **THEN** the view reads `Loading diff...`, then shows the rows, keeps them during the refresh, and then reads `boom`

### Requirement: Rows show the structure of the diff

Each chunk SHALL start with one separator row. It SHALL show the enclosing function, or `Start of file` at line 1, or else `Line N`, plus the count of unchanged lines before the chunk. The header SHALL show the folder dimmed, the added and removed counts and a bar of 5 segments. Each side with a change SHALL hold at least 1 segment. When the header lacks room, the folders SHALL be cut before the file name, and in a rename the old name before the new one; a file name SHALL be cut only when it does not fit by itself. The old name SHALL always keep room for its first letters and an ellipsis.

#### Scenario: Separator content

- **GIVEN** chunks `@@ -1,9 +1,11 @@` and `@@ -68,9 +70,16 @@ export function SavedDocView({`
- **WHEN** the diff shows
- **THEN** the first separator reads `Start of file` without a count
- **AND** the second reads `export function SavedDocView({` and `58 unchanged lines`

#### Scenario: The folder gives way first

- **GIVEN** a header for a rename of `src/old/before.ts` to `src/lib/new.ts`
- **WHEN** the header has less room than the two paths
- **THEN** the folders `src/old/` and `src/lib/` are cut first, then `before.ts`, then `new.ts`
- **AND** its text reads `src/old/before.ts → src/lib/new.ts`

#### Scenario: The old name never disappears

- **GIVEN** a header for a rename of `src/proposal.md` to `src/a-much-longer-name.md`
- **WHEN** the new name alone fills the header
- **THEN** the old name still shows at least 6 characters of width, with an ellipsis

#### Scenario: Header proportion

- **GIVEN** `src/lib/a.ts` with 62 added and 14 removed lines
- **WHEN** its header shows
- **THEN** `src/lib/` is dimmed, the counts read `+62` and `-14`, and the bar holds 4 added and 1 removed segments
- **AND** 99 added with 1 removed also gives 4 and 1

### Requirement: Changed words are marked

A removed line and an added line at the same position of a change SHALL mark the words that differ. No mark SHALL show when either line is over 500 characters or less than 40% of the longer line is common.

#### Scenario: Word marks

- **GIVEN** in turn the pairs `const total = 1;` / `const total = 2;`, `alpha beta` / `zzz qqq`, and two lines of 501 characters
- **WHEN** the diff shows each pair
- **THEN** the first marks only `1` and `2`, and the other two have no mark

### Requirement: Code shows syntax colours

The views SHALL colour TypeScript, TSX, JavaScript, JSX, JSON, Markdown, CSS, SCSS, HTML and Rust lines, also when a chunk starts inside a block. Other files SHALL stay plain. The rows SHALL show before the colours.

#### Scenario: Colours in a CSS fragment

- **GIVEN** a chunk of `a.css` that starts with `  color: red;`
- **WHEN** the colours are ready
- **THEN** `color` has the property colour

#### Scenario: A chunk that starts inside a comment

- **GIVEN** a chunk of `a.ts` with the lines ` * Returns the id.`, ` */`, `const id = 1;`
- **WHEN** the colours are ready
- **THEN** the first two lines have the comment colour and `const` has the keyword colour

#### Scenario: A language without a parser

- **GIVEN** a chunk of `a.py` with `def f():`
- **WHEN** the diff shows
- **THEN** the line has no syntax colour

### Requirement: The colours are readable in every built-in theme

Code text, syntax colours and line numbers SHALL reach a contrast of 4.5:1 on added and removed rows. Code text and syntax colours SHALL reach it on word marks too.

#### Scenario: Contrast in all themes

- **GIVEN** each built-in theme, `v1-light` included
- **WHEN** the colours of added rows, removed rows, their gutters and word marks are composed over the panel background
- **THEN** every pair above has a contrast of at least 4.5

### Requirement: The Guide view shows the same rows

The chunk lines of the Guide view SHALL show the same gutter, row colours, word marks and syntax colours as the PR Diff view. The Guide view SHALL keep its behaviour.

#### Scenario: Guide rows

- **GIVEN** a guide chunk of `a.ts` with the pair `const total = 1;` / `const total = 2;`
- **WHEN** the Guide view shows it
- **THEN** `const` has the keyword colour, only `1` and `2` are marked, and the signs read `-` and `+`
