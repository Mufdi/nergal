## 1. Moving between links

- [x] 1.1 Test (Red): "Tab enters the links from the view", "Tab at either end does what the panel did before", "A view with no links behaves as before"
- [x] 1.2 Add `src/lib/markdownLinkKeys.ts` with `Tab` and `Shift+Tab`, and install it in `src/main.tsx`.
- [x] 1.3 Mark the roots of the shared view and the annotatable view.

## 2. Every view and kind of stop

- [x] 2.1 Test (Red): "All blocks of one view form one sequence", "Placeholders and note links are stops", "A text field keeps its Tab"
- [x] 2.2 Make note links focusable in the three views and mark the image placeholder.
- [x] 2.3 Mark the transcript root. Cover one transcript link in the 2.1 tests.

## 3. Enter

- [x] 3.1 Test (Red): "Enter opens the focused link once", "Enter keeps the link focused in a Linear issue", "Enter on a link in annotation mode only follows the link", "Enter on a refused link behaves as a click"
- [x] 3.2 Add `Enter` to the guard, with the swallow of its repeats.
- [x] 3.3 Ignore a keyboard click on a link in the annotation click handler.

## 4. Images and stable content

- [x] 4.1 Test (Red): "Enter loads an image and the next Tab goes on", "Arrows move the issue cursor and the link keeps the focus", "A review letter works from a link", "A panel refresh keeps the transcript link focused"
- [x] 4.2 Memoize the markdown renderer of the shared view.
- [x] 4.3 Move the transcript renderers to module scope.
- [x] 4.4 Keep the focus on a loaded image after a click with `detail` 0.
- [x] 4.5 Test (Red): "A held Enter on a placeholder does nothing more in a vault issue"

## 5. Escape

- [x] 5.1 Test (Red): "Escape returns to the view", "Escape in a floating detail closes it on the second press"
- [x] 5.2 Add `Escape` to the guard.
- [x] 5.3 Test (Red): "A popup of the view takes Enter and Escape"
- [x] 5.4 Make the guard pass every key while the view has an open popup.

## 6. Note navigation

- [x] 6.1 Test (Red): "A note link that opens another note"
- [x] 6.2 Move the focus to the panel before a note link changes the path of the note tab.

## 7. Ring and docs

- [x] 7.1 Screenshot check: a focused link, a focused placeholder and a focused loaded image show the inset ring in WebKitGTK, in a dark and a light theme.
- [x] 7.2 Add the ring rule to `src/styles/globals.css`.
- [x] 7.3 Add a section to `docs/patterns.md` with `Tab`, `Shift+Tab`, `Enter` and `Escape` in markdown views.
- [x] 7.4 Add one entry to `docs/shortcuts.md`, under "Mode-independent exceptions".

## 8. Review fixes: popups outside the view

- [x] 8.1 Test (Red): "The notification history takes Enter and Escape", "The ports list takes Enter", "A palette opened by an agent closes with one Escape".
- [x] 8.2 Pass the key when one of those surfaces is open, the provider status detail included.
- [x] 8.3 The ports list reads the process of the selected port when `Enter` is pressed. Today its key handler keeps the empty process list from the moment it opened, so `Enter` cannot free a port until the selection changes.

## 9. Review fixes: focus after an activation

- [x] 9.1 Test (Red): "Enter on a footnote link keeps the focus on the link", "A note link to the note already open keeps its focus".
- [x] 9.2 Follow a `#` link by scrolling its target into view, without a native fragment navigation (WebKitGTK clears the focus when that navigation ends). Resolve the target inside the same markdown view.
- [x] 9.3 Move the focus to the panel only when the note link resolves to another note.
- [x] 9.4 The number of a footnote gets a box, so its ring shows (walk finding). Screenshot check in 11.3.
- [x] 9.5 The ring of a footnote number and of its return arrow goes outside the glyph (walk finding: it covered the number). Screenshot check in 11.3.

## 10. Review fix: arrows in the floating issue (FRI-789)

- [x] 10.1 Test (Red), new `src/components/linear/linearDetailArrows.test.tsx`: "The first Down reads the text of a floating issue", "Right and Left move between the text and the properties"
- [x] 10.2 `src/components/linear/LinearTaskView.tsx`: the arrows stay in the column of the cursor; `ArrowRight` and `ArrowLeft` change the column. Cause, reproduced with the whole app in the sandbox: the first 4 presses only moved a thin ring through the properties while the text stood still

- [x] 10.3 Test (Red), same file: "The arrows work from the frame of the window and from its header", "The arrows work when a slow first frame leaves the focus on the window frame", "The arrows walk every action when the text fits in the window"
- [x] 10.4 `src/components/linear/LinearTaskDetail.tsx` takes the arrows from the whole window, as the vault detail does; `src/components/floating/FloatingPanel.tsx` does not take the focus from its own content; `src/components/linear/LinearTaskView.tsx` walks every action when the text fits. The user's failure was not reproduced in the sandbox: the tests cover the focus order that produces it

## 11. Verification

- [x] 11.1 `npx tsc --noEmit`
- [x] 11.2 `pnpm test`
- [ ] 11.3 Walk: plan, spec, vault note, file preview, Linear tab, floating detail and transcript. Check `Tab`, `Enter`, `Escape` and the ring. Press `Enter` on a footnote link and check where the focus goes. Press `Enter` on a placeholder and on a link in annotation mode.
- [ ] 11.4 Walk: with a link focused, check `Ctrl+Enter`, the leader key and `Space` in a Linear issue.
