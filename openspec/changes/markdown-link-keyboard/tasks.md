## 1. Moving between links

- [ ] 1.1 Test (Red): "Tab enters the links from the view", "Tab at either end does what the panel did before", "A view with no links behaves as before"
- [ ] 1.2 Add `src/lib/markdownLinkKeys.ts` with `Tab` and `Shift+Tab`, and install it in `src/main.tsx`.
- [ ] 1.3 Mark the roots of the shared view and the annotatable view.

## 2. Every view and kind of stop

- [ ] 2.1 Test (Red): "All blocks of one view form one sequence", "Placeholders and note links are stops", "A text field keeps its Tab"
- [ ] 2.2 Make note links focusable in the three views and mark the image placeholder.
- [ ] 2.3 Mark the transcript root. Cover one transcript link in the 2.1 tests.

## 3. Enter

- [ ] 3.1 Test (Red): "Enter opens the focused link once", "Enter keeps the link focused in a Linear issue", "Enter on a link in annotation mode only follows the link", "Enter on a refused link behaves as a click"
- [ ] 3.2 Add `Enter` to the guard, with the swallow of its repeats.
- [ ] 3.3 Ignore a keyboard click on a link in the annotation click handler.

## 4. Images and stable content

- [ ] 4.1 Test (Red): "Enter loads an image and the next Tab goes on", "Arrows move the issue cursor and the link keeps the focus", "A review letter works from a link", "A panel refresh keeps the transcript link focused"
- [ ] 4.2 Memoize the markdown renderer of the shared view.
- [ ] 4.3 Move the transcript renderers to module scope.
- [ ] 4.4 Keep the focus on a loaded image after a click with `detail` 0.
- [ ] 4.5 Test (Red): "A held Enter on a placeholder does nothing more in a vault issue"

## 5. Escape

- [ ] 5.1 Test (Red): "Escape returns to the view", "Escape in a floating detail closes it on the second press"
- [ ] 5.2 Add `Escape` to the guard.
- [ ] 5.3 Test (Red): "A popup of the view takes Enter and Escape"
- [ ] 5.4 Make the guard pass every key while the view has an open popup.

## 6. Note navigation

- [ ] 6.1 Test (Red): "A note link that opens another note"
- [ ] 6.2 Move the focus to the panel before a note link changes the path of the note tab.

## 7. Ring and docs

- [ ] 7.1 Screenshot check: a focused link, a focused placeholder and a focused loaded image show the inset ring in WebKitGTK, in a dark and a light theme.
- [ ] 7.2 Add the ring rule to `src/styles/globals.css`.
- [ ] 7.3 Add a section to `docs/patterns.md` with `Tab`, `Shift+Tab`, `Enter` and `Escape` in markdown views.
- [ ] 7.4 Add one entry to `docs/shortcuts.md`, under "Mode-independent exceptions".

## 8. Verification

- [ ] 8.1 `npx tsc --noEmit`
- [ ] 8.2 `pnpm test`
- [ ] 8.3 Walk: plan, spec, vault note, file preview, Linear tab, floating detail and transcript. Check `Tab`, `Enter`, `Escape` and the ring. Press `Enter` on a footnote link and check where the focus goes. Press `Enter` on a placeholder and on a link in annotation mode.
- [ ] 8.4 Walk: with a link focused, check `Ctrl+Enter`, the leader key and `Space` in a Linear issue.
