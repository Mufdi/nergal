Read `implementation.md` first. It holds the verified anchors, the FRI-639 symbols this change uses, the execution order and the per-step plan. Build after FRI-639 (`session-panes`).

## 1. Placement and menu helpers

- [x] 1.1 Test (Red): `src/lib/sessionOpenIntent.test.ts` (node env) for `openPlacement` ("A plain click opens in the focused pane": no modifier gives `focused`; "Ctrl+click opens beside": `ctrlKey` only gives `beside`; "Ctrl+Shift+click keeps the focused placement", plus `Ctrl+Alt` and `Ctrl+Meta` giving `focused`), `ctrlEnterOwner` ("Ctrl+Enter on a selected session row" gives `sidebar`; "Ctrl+Enter on a workspace row keeps fullscreen" and "Ctrl+Enter in the terminal keeps fullscreen" give `fullscreen`; a text field gives `field`; `SIDEBAR_SELECTED_SESSION_SELECTOR` equals `[data-nav-selected='true'][data-session-id]`), and `sessionMenuItems` ("Menu of a session in no pane" gives `open-beside, rename, delete`; "Menu of a session in one of two panes" on the TopBar gives `move-to-tab, close-tab`; "Menu of the only pane session" with `canDelete` false gives `rename`; a `completed` session gets no `open-beside`)
- [x] 1.2 Implement `src/lib/sessionOpenIntent.ts` (implementation.md step 1), with no Jotai and no DOM import

## 2. Placement store actions

- [x] 2.1 Test (Red): `src/stores/sessionPlacement.test.ts` (node env; `beforeEach` resets `paneLayoutAtom`, `sessionTabIdsAtom`, `workspacesAtom`, `freshSessionsAtom` and the toast spy) for `openSessionAction` ("A plain click opens in the focused pane": `[s1, s2]` focused 0 + `s3` `focused` gives `[s3, s2]`; "Ctrl+click opens beside": `[s1]` + `s2` `beside` with capacity 2 gives `[s1, s2]` focused 1; "Ctrl+click on a pane session focuses its pane"; "Ctrl+click with no room" returns `no-room` and keeps `[s1, s2]`), `addAndPlaceSessionAction` ("Enter creates in the focused pane"; "Ctrl+Enter creates beside" with `s9` in the fresh set; "Ctrl+Enter creation without room": `[s1, s2]` focused 1, capacity 2 gives `[s1, s9]` focused 1 and exactly one toast with the spec description), and `moveSessionToTabAction` ("Move to tab keeps the session": `[s1, s2]` focused 1 gives `[s1]` and the tabs stay `[s1, s2]`; "Move to tab on a session in no pane does nothing"; `[s1]` stays `[s1]`)
- [x] 2.2 Implement `src/stores/sessionPlacement.ts` (implementation.md step 2); share the add, expand and fresh steps with `addAndActivateSessionAtom`; no action calls `terminalService`
- [x] 2.3 Run `src/stores/sessionActivation.test.ts` unchanged; it stays green

## 3. Menu primitive and session menu

- [x] 3.1 Screenshot check: the session menu on a sidebar row and on a TopBar tab vs the surface rules of `docs/design.md` §7.5 (`border border-border bg-card`, `text-[11px]` rows, `bg-secondary` highlight), in a dark and a light theme (user walk 2026-12-02: row F9)
- [x] 3.2 Create `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu` and `@base-ui/react/context-menu`, following `src/components/ui/select.tsx` (implementation.md step 3)
- [x] 3.3 Create `src/components/session/SessionMenu.tsx`: items from `sessionMenuItems`, labels from `MENU_LABELS`, the `Ctrl+click` hint on `Open beside`, the picked-item ref (cleared in `onOpenChange(true)`), in `onOpenChangeComplete(false)` the sidebar row focus first and then the action, `finalFocus` per surface (sidebar: `false` for `rename`, `delete`, `open-beside`, else the row ref; TopBar: `false`), `onClosed`

## 4. Sidebar entries

- [x] 4.1 Test (Red): covered by 1.1 (`openPlacement`) and 2.1 (`openSessionAction`, `moveSessionToTabAction`); the DOM wiring ("Enter on a menu item runs only that item", "Move to tab from the hover menu stays moved", "The hover button stays while its menu is open", the focus after close ("Arrows work after Move to tab from the sidebar", "A canceled delete returns to the row", "Escape on the hover menu with the pointer away"), "The highlighted row opens, not a stale index", "Enter opens the highlighted row", "A row with DOM focus does not open a second session") is covered by walk 9.3, 9.5 and 9.6
- [x] 4.2 `src/components/session/SessionRow.tsx`: `data-session-id`, placement-aware click that ignores targets outside the row's DOM, no row `onKeyDown`, `onOpenBeside` / `onMoveToTab` props, context-menu trigger on the row, `Session actions` hover button (`aria-label`, Tooltip, stops propagation), `menuOpen` keeping the hover group displayed, `menuOpen` turning false only in `onOpenChangeComplete(false)`, menu `Rename` and `Delete` run from `onOpenChangeComplete(false)` after `rowRef.current?.focus()`, `rowRef` passed to `SessionMenu`
- [x] 4.3 `src/components/layout/Sidebar.tsx`: `handleSessionClick(session, placement)` through `openSessionAction` (no focus move on `no-room`), the new `SessionRow` props, the collapsed-icon modifier click, the `[role="menu"]` guard in `handleSidebarKeyDown` and in the hover-letter listener, the guard order and the `Ctrl+Enter` branch (`event.code` `Enter` / `NumpadEnter`, row from `SIDEBAR_SELECTED_SESSION_SELECTOR`, synthetic `click` with `ctrlKey`), the plain `Enter` branch resolving its row through `[data-nav-selected='true']`

## 5. Ctrl+Enter yield

- [x] 5.1 Test (Red): covered by the `ctrlEnterOwner` cases in 1.1
- [x] 5.2 `src/hooks/useKeyboardShortcuts.ts` (`:281-287`, `:351`): compute `inSidebarZone` and `sidebarSessionSelected` (through `SIDEBAR_SELECTED_SESSION_SELECTOR`), and return from `fullscreen-terminal` when `ctrlEnterOwner(...)` is not `fullscreen`

## 6. New-session modal

- [x] 6.1 Test (Red): covered by the `addAndPlaceSessionAction` cases in 2.1; the modal keys ("Ctrl+Enter from the startup-command input", "Ctrl+Enter on the remove-shell button keeps the shell", the add-shell row, a suggestion chip) are covered by walk 9.4
- [x] 6.2 `src/components/session/AgentPickerModal.tsx`: `onPick` placement argument, `commit(idx, placement)`, the `Ctrl+Enter` branch before the add-shell branch, the same branch first in the suggestion-chip and remove-shell `onKeyDown` handlers, `openPlacement(e)` in the three input `Enter` branches, the `Ctrl+Enter · create beside` key hint
- [x] 6.3 `src/components/layout/Sidebar.tsx`: `spawnSession` placement through `addAndPlaceSessionAction`, and the modal mount forwards the placement

## 7. TopBar entries

- [x] 7.1 Test (Red): covered by 1.1 and 2.1; the trigger and the focus ("Escape on the TopBar menu returns to the terminal", "Typing works after Close tab from the TopBar") are covered by walk 9.5
- [x] 7.2 `src/components/layout/TopBar.tsx`: placement-aware tab click with the outside-target guard, `key={tabId}` on `ContextMenuRoot`, context-menu trigger rendered through the existing tab button (keeping `aria-current` and `PANE_MARKER_CLASS`), `SessionMenu` with `Close tab`, `finalFocus={false}`, terminal focus after every close

## 8. Docs

- [x] 8.1 `docs/patterns.md` §1.6 and §1.3: the open placement rule, the sidebar `Ctrl+Enter` rule, `leader u` as the pane-to-tab move; do not touch `docs/shortcuts.md`
- [x] 8.2 `docs/design.md` §7.2: the `dropdown-menu.tsx` primitive replaces the gap note

## 8b. Review fixes

- [x] 8b.1 Test (Red): `src/lib/sessionOpenIntentReview.test.ts` ("A rebound fullscreen key still toggles fullscreen in the sidebar": `isCtrlEnterChord` true only for `Ctrl+Enter` and `Ctrl+NumpadEnter`, false for a rebound key and for `Ctrl+Shift/Alt/Meta+Enter`; `ctrlEnterOwner` with `ctrlEnterPressed: false` gives `fullscreen`) and `src/stores/sessionPlacementReview.test.ts` (a replace returns `replaced`, not `focused`; a session created in the focused pane and one created beside without room both start in the fresh set); the DOM findings below are covered by walk 9.3, 9.5, 9.6, 9.11 and 9.12 (done: `src/lib/sessionOpenIntent.ts:56`, `src/stores/sessionPlacement.ts:18`)
- [x] 8b.2 Frontend Important: the global dispatcher steps aside while a menu is open: add `document.querySelector('[role="menu"]')` next to the dialog check so `Ctrl+Enter`, `Alt+arrows` and leader chords do nothing under an open menu (`src/hooks/useKeyboardShortcuts.ts:261`; walk 9.6) (done: `src/hooks/useKeyboardShortcuts.ts:266-269`)
- [x] 8b.3 Frontend Important: after a menu opens on a row, `sidebarSelectedIdxAtom` follows that row so `data-nav-selected` and DOM focus agree after dismiss, `Move to tab` and a canceled `Delete` (`src/components/session/SessionRow.tsx:236`, `src/components/session/SessionMenu.tsx:55`, `src/components/layout/Sidebar.tsx:71`; walk 9.5) (done: `src/components/session/SessionRow.tsx:76,101`)
- [x] 8b.4 Frontend Important: `Enter` on the focused `Session actions` button does not reach the sidebar activation: add `button` / `[aria-haspopup]` to the guard of `handleSidebarKeyDown` (`src/components/layout/Sidebar.tsx:137`; walk 9.11) (done: `src/components/layout/Sidebar.tsx:145`)
- [x] 8b.5 Frontend nit: move `TabMenuShell` below the doc comment of `pinnedChipTooltip` so the comment documents the right function (`src/components/layout/TopBar.tsx:144`) (done: `src/components/layout/TopBar.tsx:144,179`)
- [x] 8b.6 Frontend nit: extract the `render` trigger elements to consts or re-indent them so the diff reads as a wrap, not a rewrite (`src/components/session/SessionRow.tsx:115`, `src/components/layout/TopBar.tsx:546`) (done: `src/components/session/SessionRow.tsx` (`rowElement`), `src/components/layout/TopBar.tsx:548`)
- [x] 8b.7 Frontend nit: assign `optionsRef.current` in a layout effect instead of during render (`src/components/session/SessionMenu.tsx:30`) (done: `src/components/session/SessionMenu.tsx:30`)
- [x] 8b.8 Frontend nit: drop the second `focusTerminalAfterMenu()` call from `handleOpenBeside`, `onClosed` already runs it (`src/components/layout/TopBar.tsx:432`, `:550`) (done: `src/components/layout/TopBar.tsx:437-443,573`)
- [x] 8b.9 Frontend nit: add `select-none` to `MenuItem` (`src/components/ui/dropdown-menu.tsx:40`) (done: `src/components/ui/dropdown-menu.tsx:47`)
- [x] 8b.10 Adversarial Important: the fullscreen yield applies only to the actual `Ctrl+Enter` key: compute `ctrlEnterPressed` with `isCtrlEnterChord(event)` and pass it to `ctrlEnterOwner`, so a rebound `fullscreen-terminal` key still toggles fullscreen from the sidebar (`src/hooks/useKeyboardShortcuts.ts:355`, `src/lib/sessionOpenIntent.ts:27`; walk 9.12; spec scenario "A rebound fullscreen key still toggles fullscreen in the sidebar") (done: `src/hooks/useKeyboardShortcuts.ts:364`, `src/lib/sessionOpenIntent.ts:27`)
- [x] 8b.11 Adversarial Important: a right-click inside the open hover menu does not open the row's context menu: stop `onContextMenu` propagation on the menu popup or render the hover `MenuRoot` outside the `ContextMenuTrigger` element (`src/components/session/SessionRow.tsx:229`, `src/components/ui/dropdown-menu.tsx`; walk 9.6) (done: `src/components/ui/dropdown-menu.tsx:28`)
- [x] 8b.12 Adversarial nit: `docs/design.md` drift: the menu row padding rule says `px-3 py-1.5` while §7.2 and `dropdown-menu.tsx:42` use `px-2 py-1`, so align the rule with the primitive, and move §7.2 out of "Open decisions & gaps" as a resolved primitive (`docs/design.md:672`, `:676`, `:697`) (done: `docs/design.md:673-681`)
- [x] 8b.13 Adversarial nit: a `Ctrl+click` on a collapsed-sidebar icon sets zone `terminal` and runs `focusActive()` after a non-refused open, as `handleSessionClick` does (design D1; `src/components/layout/Sidebar.tsx:310`; walk 9.3) (done: `src/components/layout/Sidebar.tsx:319`)
- [x] 8b.14 Adversarial nit: the "starts fresh in both placements" test asserts the fresh set in the focused case too (done in `sessionPlacementReview.test.ts`; the locked `sessionPlacement.test.ts` stays untouched) (done: `src/stores/sessionPlacementReview.test.ts`)
- [x] 8b.15 Adversarial nit: `openSessionAction` returns `replaced` after a replace, so `focused` keeps meaning "focused an existing pane"; the return type becomes `OpenPaneResult | "replaced"` (`src/stores/sessionPlacement.ts:16`) (done: `src/stores/sessionPlacement.ts:15-18`)
- [x] 8b.16 Adversarial nit: write the `continue` launch mode after the no-room check so a refused open leaves no entry (`src/components/layout/Sidebar.tsx:644`; no seam without the DOM, covered by walk 9.3 and the code read) (done: `src/components/layout/Sidebar.tsx:652-654`)

## 8d. Walk 3 fixes

- [x] 8d.1 Test (Red): `src/lib/sessionQuickAction.test.ts` (`sessionQuickAction` in `src/lib/sessionOpenIntent.ts` returns `{id, label}` for `Open beside` (in no pane, not completed) or `Move to tab` (in a pane of 2 or more), null otherwise, and agrees with `sessionMenuItems`)
- [x] 8d.2 Remove the `Session actions` hover button and its `MenuRoot` from `src/components/session/SessionRow.tsx`; add the quick-action hover button (Tooltip, `aria-label` and tooltip from `sessionQuickAction`, runs `onOpenBeside` or `onMoveToTab` directly, stops propagation) beside Rename and Delete; the right-click context menu stays; drop the now-dead `menuOpen` hover-state wiring and the `Enter` guard for `[aria-haspopup]` only if nothing else needs it (`src/components/layout/Sidebar.tsx:145`)
- [x] 8d.3 Walk, quick-action button: hover a row in no pane; `Open beside` opens it beside and focuses the new pane; hover a pane session of 2; `Move to tab` closes its pane; Tab onto the button on a non-highlighted row and press `Enter`; only that action runs; the right-click menu is unchanged (user walk 2026-12-02: row G1, G2, G3)

## 9. Verification

- [x] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected; must stay green)
- [x] 9.2 `npx tsc --noEmit` and `pnpm test`
- [x] 9.3 Walk, sidebar and TopBar entries: (user walk 2026-12-02: rows B1, B2)
  - With one pane, click a session (it replaces the pane), then `Ctrl+click` another (it opens beside and takes the keyboard). `Ctrl+click` a session that is already in a pane (its pane gets focus).
  - `Ctrl+click` an idle session that has no terminal; it opens beside and Claude Code resumes its own conversation (earlier messages show).
  - `Ctrl+click` a TopBar tab that is in no pane, and a collapsed-sidebar icon (`Ctrl+B` first); each opens beside, and after the icon the keys reach the new pane's terminal.
  - With the terminal focused and no room, `Ctrl+click` a session in the sidebar; the toast `No room for another pane` shows, the layout does not change, the zone is `sidebar` with the clicked row focused, and `ArrowDown` moves the sidebar highlight.
  - With the sidebar zone focused and a session row selected by arrows, `Ctrl+Enter` opens it beside and fullscreen does not toggle. Enter the sidebar with `Alt+←` and press `Ctrl+Enter` right away; the highlighted first row opens beside. Enter it again with `Alt+←` and press `Enter`; the highlighted first row opens in the focused pane. With a workspace row selected, `Ctrl+Enter` toggles fullscreen. After selecting a row and moving to the terminal, `Ctrl+Enter` toggles fullscreen.
  - Right-click row `s3`, press `Escape`, then with row `s2` highlighted press `Ctrl+Enter`; exactly one pane opens, with `s2`.
- [x] 9.4 Walk, new-session modal: `Enter` creates in the focused pane; `Ctrl+Enter` from the agent row, the startup-command input, an environment-shell input, a focused suggestion chip and a focused remove-shell button creates beside, and the shell list stays as it was; with no room, `Ctrl+Enter` creates in the focused pane and shows `Opened in the focused pane. Each pane needs at least 60 columns.`; the key hints show `Ctrl+Enter create beside` (user walk 2026-12-02: rows B3)
- [x] 9.5 Walk, menu: (user walk 2026-12-02: rows B4)
  - Right-click a sidebar row and a TopBar tab. The hover `Session actions` button opens the menu without opening the session; move the pointer onto the open menu and the button stays and the menu does not jump.
  - From both sidebar menus (right-click and hover button) run each item: `Open beside` opens and focuses the new pane; `Move to tab` closes the pane, the session does not come back into the focused pane, and `ArrowDown` then moves the sidebar highlight (the row kept the focus); `Rename` shows the input with the caret, type a name and `Enter` saves it; `Delete` opens the confirm and does not open the session, and after Cancel `ArrowDown` moves the sidebar highlight.
  - Open the hover menu, move the pointer outside the row, press `Escape`; the row holds the focus and `ArrowDown` moves the sidebar highlight.
  - From the TopBar menu run `Close tab`, then type: the keys reach the focused pane. Repeat with `Move to tab` and with `Escape`.
  - A TopBar tab still drags to reorder, closes on middle-click, and keeps its pane marker underline (focused and other) with 2 panes.
- [x] 9.6 Walk, menu keys: with a sidebar row selected, open the menu of another row by right-click and then by the hover button, and press `Enter` on an item each time; only that item runs. Type `d` and `r` inside the open menu; no delete or rename starts (user walk 2026-12-02: rows B4)
  - Right-click an item inside the open hover menu; no second menu opens and the first stays.
  - With any menu open, press `Ctrl+Enter`, `Alt+←` and a leader chord; nothing happens under the menu (no fullscreen toggle, no pane walk).
- [x] 9.7 "The registry gains no entry": the diff of `src/stores/shortcuts.ts` against the FRI-639 build adds no registry entry
- [x] 9.8 Walk, no restart: give a pane session long scrollback, `Move to tab`, then `Open beside` it again; the scrollback is intact and the agent did not restart; `leader u` on the focused pane does the same move (user walk 2026-12-02: rows A5, B4)
- [x] 9.9 Comment audit: `git diff -U0 <FRI-639 build base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [x] 9.10 Path check: no real machine path in the change directory or the diff
- [x] 9.11 Superseded by walk 3 (2026-12-02): the `Session actions` hover button is removed, so the walk of its focus and highlight is replaced by 8d.3 and the automated spec scenario "Enter on the focused hover button does not open the highlighted row"
- [x] 9.12 Walk, rebound fullscreen: rebind `fullscreen-terminal` to another key, focus the sidebar on a session row, and press it; fullscreen toggles (covered by automated test 2026-12-02: `src/lib/sessionOpenIntentReview.test.ts` "a rebound fullscreen key in the sidebar still toggles fullscreen")
