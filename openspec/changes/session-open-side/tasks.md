Read `implementation.md` first. It holds the verified anchors, the FRI-639 symbols this change uses, the execution order and the per-step plan. Build after FRI-639 (`session-panes`).

## 1. Placement and menu helpers

- [ ] 1.1 Test (Red): `src/lib/sessionOpenIntent.test.ts` (node env) for `openPlacement` ("A plain click opens in the focused pane": no modifier gives `focused`; "Ctrl+click opens beside": `ctrlKey` only gives `beside`; "Ctrl+Shift+click keeps the focused placement", plus `Ctrl+Alt` and `Ctrl+Meta` giving `focused`), `ctrlEnterOwner` ("Ctrl+Enter on a selected session row" gives `sidebar`; "Ctrl+Enter on a workspace row keeps fullscreen" and "Ctrl+Enter in the terminal keeps fullscreen" give `fullscreen`; a text field gives `field`; `SIDEBAR_SELECTED_SESSION_SELECTOR` equals `[data-nav-selected='true'][data-session-id]`), and `sessionMenuItems` ("Menu of a session in no pane" gives `open-beside, rename, delete`; "Menu of a session in one of two panes" on the TopBar gives `move-to-tab, close-tab`; "Menu of the only pane session" with `canDelete` false gives `rename`; a `completed` session gets no `open-beside`)
- [ ] 1.2 Implement `src/lib/sessionOpenIntent.ts` (implementation.md step 1), with no Jotai and no DOM import

## 2. Placement store actions

- [ ] 2.1 Test (Red): `src/stores/sessionPlacement.test.ts` (node env; `beforeEach` resets `paneLayoutAtom`, `sessionTabIdsAtom`, `workspacesAtom`, `freshSessionsAtom` and the toast spy) for `openSessionAction` ("A plain click opens in the focused pane": `[s1, s2]` focused 0 + `s3` `focused` gives `[s3, s2]`; "Ctrl+click opens beside": `[s1]` + `s2` `beside` with capacity 2 gives `[s1, s2]` focused 1; "Ctrl+click on a pane session focuses its pane"; "Ctrl+click with no room" returns `no-room` and keeps `[s1, s2]`), `addAndPlaceSessionAction` ("Enter creates in the focused pane"; "Ctrl+Enter creates beside" with `s9` in the fresh set; "Ctrl+Enter creation without room": `[s1, s2]` focused 1, capacity 2 gives `[s1, s9]` focused 1 and exactly one toast with the spec description), and `moveSessionToTabAction` ("Move to tab keeps the session": `[s1, s2]` focused 1 gives `[s1]` and the tabs stay `[s1, s2]`; "Move to tab on a session in no pane does nothing"; `[s1]` stays `[s1]`)
- [ ] 2.2 Implement `src/stores/sessionPlacement.ts` (implementation.md step 2); share the add, expand and fresh steps with `addAndActivateSessionAtom`; no action calls `terminalService`
- [ ] 2.3 Run `src/stores/sessionActivation.test.ts` unchanged; it stays green

## 3. Menu primitive and session menu

- [ ] 3.1 Screenshot check: the session menu on a sidebar row and on a TopBar tab vs the surface rules of `docs/design.md` §7.5 (`border border-border bg-card`, `text-[11px]` rows, `bg-secondary` highlight), in a dark and a light theme
- [ ] 3.2 Create `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu` and `@base-ui/react/context-menu`, following `src/components/ui/select.tsx` (implementation.md step 3)
- [ ] 3.3 Create `src/components/session/SessionMenu.tsx`: items from `sessionMenuItems`, labels from `MENU_LABELS`, the `Ctrl+click` hint on `Open beside`, the picked-item ref (cleared in `onOpenChange(true)`), in `onOpenChangeComplete(false)` the sidebar row focus first and then the action, `finalFocus` per surface (sidebar: `false` for `rename`, `delete`, `open-beside`, else the row ref; TopBar: `false`), `onClosed`

## 4. Sidebar entries

- [ ] 4.1 Test (Red): covered by 1.1 (`openPlacement`) and 2.1 (`openSessionAction`, `moveSessionToTabAction`); the DOM wiring ("Enter on a menu item runs only that item", "Move to tab from the hover menu stays moved", "The hover button stays while its menu is open", the focus after close ("Arrows work after Move to tab from the sidebar", "A canceled delete returns to the row", "Escape on the hover menu with the pointer away"), "The highlighted row opens, not a stale index", "Enter opens the highlighted row", "A row with DOM focus does not open a second session") is covered by walk 9.3, 9.5 and 9.6
- [ ] 4.2 `src/components/session/SessionRow.tsx`: `data-session-id`, placement-aware click that ignores targets outside the row's DOM, no row `onKeyDown`, `onOpenBeside` / `onMoveToTab` props, context-menu trigger on the row, `Session actions` hover button (`aria-label`, Tooltip, stops propagation), `menuOpen` keeping the hover group displayed, `menuOpen` turning false only in `onOpenChangeComplete(false)`, menu `Rename` and `Delete` run from `onOpenChangeComplete(false)` after `rowRef.current?.focus()`, `rowRef` passed to `SessionMenu`
- [ ] 4.3 `src/components/layout/Sidebar.tsx`: `handleSessionClick(session, placement)` through `openSessionAction` (no focus move on `no-room`), the new `SessionRow` props, the collapsed-icon modifier click, the `[role="menu"]` guard in `handleSidebarKeyDown` and in the hover-letter listener, the guard order and the `Ctrl+Enter` branch (`event.code` `Enter` / `NumpadEnter`, row from `SIDEBAR_SELECTED_SESSION_SELECTOR`, synthetic `click` with `ctrlKey`), the plain `Enter` branch resolving its row through `[data-nav-selected='true']`

## 5. Ctrl+Enter yield

- [ ] 5.1 Test (Red): covered by the `ctrlEnterOwner` cases in 1.1
- [ ] 5.2 `src/hooks/useKeyboardShortcuts.ts` (`:281-287`, `:351`): compute `inSidebarZone` and `sidebarSessionSelected` (through `SIDEBAR_SELECTED_SESSION_SELECTOR`), and return from `fullscreen-terminal` when `ctrlEnterOwner(...)` is not `fullscreen`

## 6. New-session modal

- [ ] 6.1 Test (Red): covered by the `addAndPlaceSessionAction` cases in 2.1; the modal keys ("Ctrl+Enter from the startup-command input", "Ctrl+Enter on the remove-shell button keeps the shell", the add-shell row, a suggestion chip) are covered by walk 9.4
- [ ] 6.2 `src/components/session/AgentPickerModal.tsx`: `onPick` placement argument, `commit(idx, placement)`, the `Ctrl+Enter` branch before the add-shell branch, the same branch first in the suggestion-chip and remove-shell `onKeyDown` handlers, `openPlacement(e)` in the three input `Enter` branches, the `Ctrl+Enter · create beside` key hint
- [ ] 6.3 `src/components/layout/Sidebar.tsx`: `spawnSession` placement through `addAndPlaceSessionAction`, and the modal mount forwards the placement

## 7. TopBar entries

- [ ] 7.1 Test (Red): covered by 1.1 and 2.1; the trigger and the focus ("Escape on the TopBar menu returns to the terminal", "Typing works after Close tab from the TopBar") are covered by walk 9.5
- [ ] 7.2 `src/components/layout/TopBar.tsx`: placement-aware tab click with the outside-target guard, `key={tabId}` on `ContextMenuRoot`, context-menu trigger rendered through the existing tab button (keeping `aria-current` and `PANE_MARKER_CLASS`), `SessionMenu` with `Close tab`, `finalFocus={false}`, terminal focus after every close

## 8. Docs

- [ ] 8.1 `docs/patterns.md` §1.6 and §1.3: the open placement rule, the sidebar `Ctrl+Enter` rule, `leader u` as the pane-to-tab move; do not touch `docs/shortcuts.md`
- [ ] 8.2 `docs/design.md` §7.2: the `dropdown-menu.tsx` primitive replaces the gap note

## 9. Verification

- [ ] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected; must stay green)
- [ ] 9.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 9.3 Walk, sidebar and TopBar entries:
  - With one pane, click a session (it replaces the pane), then `Ctrl+click` another (it opens beside and takes the keyboard). `Ctrl+click` a session that is already in a pane (its pane gets focus).
  - `Ctrl+click` an idle session that has no terminal; it opens beside and Claude Code resumes its own conversation (earlier messages show).
  - `Ctrl+click` a TopBar tab that is in no pane, and a collapsed-sidebar icon (`Ctrl+B` first); each opens beside.
  - With the terminal focused and no room, `Ctrl+click` a session in the sidebar; the toast `No room for another pane` shows, the layout does not change, the zone is `sidebar` with the clicked row focused, and `ArrowDown` moves the sidebar highlight.
  - With the sidebar zone focused and a session row selected by arrows, `Ctrl+Enter` opens it beside and fullscreen does not toggle. Enter the sidebar with `Alt+←` and press `Ctrl+Enter` right away; the highlighted first row opens beside. Enter it again with `Alt+←` and press `Enter`; the highlighted first row opens in the focused pane. With a workspace row selected, `Ctrl+Enter` toggles fullscreen. After selecting a row and moving to the terminal, `Ctrl+Enter` toggles fullscreen.
  - Right-click row `s3`, press `Escape`, then with row `s2` highlighted press `Ctrl+Enter`; exactly one pane opens, with `s2`.
- [ ] 9.4 Walk, new-session modal: `Enter` creates in the focused pane; `Ctrl+Enter` from the agent row, the startup-command input, an environment-shell input, a focused suggestion chip and a focused remove-shell button creates beside, and the shell list stays as it was; with no room, `Ctrl+Enter` creates in the focused pane and shows `Opened in the focused pane. Each pane needs at least 60 columns.`; the key hints show `Ctrl+Enter create beside`
- [ ] 9.5 Walk, menu:
  - Right-click a sidebar row and a TopBar tab. The hover `Session actions` button opens the menu without opening the session; move the pointer onto the open menu and the button stays and the menu does not jump.
  - From both sidebar menus (right-click and hover button) run each item: `Open beside` opens and focuses the new pane; `Move to tab` closes the pane, the session does not come back into the focused pane, and `ArrowDown` then moves the sidebar highlight (the row kept the focus); `Rename` shows the input with the caret, type a name and `Enter` saves it; `Delete` opens the confirm and does not open the session, and after Cancel `ArrowDown` moves the sidebar highlight.
  - Open the hover menu, move the pointer outside the row, press `Escape`; the row holds the focus and `ArrowDown` moves the sidebar highlight.
  - From the TopBar menu run `Close tab`, then type: the keys reach the focused pane. Repeat with `Move to tab` and with `Escape`.
  - A TopBar tab still drags to reorder, closes on middle-click, and keeps its pane marker underline (focused and other) with 2 panes.
- [ ] 9.6 Walk, menu keys: with a sidebar row selected, open the menu of another row by right-click and then by the hover button, and press `Enter` on an item each time; only that item runs. Type `d` and `r` inside the open menu; no delete or rename starts
- [ ] 9.7 "The registry gains no entry": the diff of `src/stores/shortcuts.ts` against the FRI-639 build adds no registry entry
- [ ] 9.8 Walk, no restart: give a pane session long scrollback, `Move to tab`, then `Open beside` it again; the scrollback is intact and the agent did not restart; `leader u` on the focused pane does the same move
- [ ] 9.9 Comment audit: `git diff -U0 <FRI-639 build base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [ ] 9.10 Path check: no real machine path in the change directory or the diff
