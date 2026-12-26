## 1. Settings values

- [ ] 1.1 Test (Red): "An agent sets a corner"
- [ ] 1.2 Add the two config fields and their settable keys (plan, step 1)

## 2. Position

- [ ] 2.1 Test (Red): "The browser corner applies while a page is visible", "An unknown corner value falls back to the default"
- [ ] 2.2 Widen the position helper and add the optional fields to the config type (plan, step 2)

## 3. One stack

- [ ] 3.1 Test (Red): "A chosen corner moves toasts and the card", "The card sits at the edge and the toasts beside it", "A change of corner keeps toasts and the card draft". Mock the new stack in the shared autosave test support, so the app tests mount without an error
- [ ] 3.2 Test (Red): "A full stack stays inside the window" (the test checks the limit and which part scrolls; the walk checks the pixels)
- [ ] 3.3 Make the toaster the corner container and add the notice stack (plan, steps 3 and 4)
- [ ] 3.4 Take the position off the card and delete the old side helper with its test (plan, step 5)

## 4. Dialogs

- [ ] 4.1 Test (Red): "A click on a toast keeps the dialog open" (it fails today on the level; the click itself is a guard)
- [ ] 4.2 Raise the stack level from 50 to 60 (plan, decision 6)

## 5. Settings fields

- [ ] 5.1 Test (Red): "Settings changes a corner", "Settings shows the default for an unknown corner value"
- [ ] 5.2 Add the two fields to the Notifications section (plan, step 6)
- [ ] 5.3 Update the two docs passages (plan, step 7)

## 6. Unchanged behaviour in the modified requirements

- [ ] 6.1 Test (Red): "The region moves left while a page is visible", "A toast is not a dialog", "Toasts stay visible beside the dock", "Worktree and resume requests stay visible beside the dock". Existing tests cover the defaults; keep them green, and assert the card side in the stack test where the old helper test goes away
- [ ] 6.2 Test (Red): "Command palette hides the page", "Toolbar port menu hides the page", "The browser's own floating panel does not hide the page", "Tab strip tooltip does not hide the page", "Fullscreen terminal and quake cover the page", "Tab overflow and editors dropdown cover the page", "Floating panel over the page hides it", "Overlay outside the slot is ignored", "Nested overlays keep it hidden". Copied unchanged with the requirement; no new test, the existing suite stays green

## 7. Verification

- [ ] 7.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check` (in this batch, through the worktree cargo wrapper)
- [ ] 7.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 7.3 Walk W1: each of the four corners with 1 toast and 1 request: nothing covers the other or the top bar window buttons
- [ ] 7.4 Walk W2: with Settings open, click a toast and its close button: Settings stays open and the next Tab stays in the dialog
- [ ] 7.5 Walk W3: with a docked Browser page, the notices use the browser corner and are fully visible
- [ ] 7.6 Walk W4: in a short window with a request in edit mode and 5 toasts, in a bottom and in a top corner: the card stays whole, the toasts scroll, the newest toast is fully visible and the preset menu is not cut
- [ ] 7.7 Walk W5: F6 reaches the toasts and returns to the terminal from a top corner
