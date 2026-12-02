# Review

## Frontend review

reviewer: frontend · verdict: PASS_WITH_NOTES · scope: `git diff 5a861344..HEAD -- src docs` (14 files, +701/-40), static review, no rendered app.

### Important

- 🟡 Dispatcher has no open-menu guard. `src/hooks/useKeyboardShortcuts.ts:261` steps aside only for `[data-slot="dialog-content"]`. The session menu is a modal Base UI popup in a portal, so its target is outside every `[data-focus-zone]`. `Ctrl+Enter` inside an open menu gets `ctrlEnterOwner` = `"fullscreen"` (`:355-358`) and toggles fullscreen under the popup. `Alt+arrows` and leader chords also run while a menu holds focus. The sidebar handlers got a `[role="menu"]` guard (`Sidebar.tsx:96,143`); the global hook did not → add `document.querySelector('[role="menu"]')` to the dialog-open early return, or at least to the `fullscreen-terminal` yield.
- 🟡 Right-click row vs highlight drift. `SessionRow.tsx:236-241` and `SessionMenu.tsx:55` focus the right-clicked row after close, but `data-nav-selected` is driven by `sidebarSelectedIdxAtom`, which a right-click and the zone root's mouse down do not move (`Sidebar.tsx:71-75`). After a dismiss, a `Move to tab` or a canceled `Delete` on row B, the DOM focus is on B and the highlight on A, and `Enter` / `Ctrl+Enter` now act on A (the sidebar handler reads the highlight, `Sidebar.tsx:181`, row `onKeyDown` removed). Design D5 says the moved session "stays highlighted under the cursor"; nothing sets that → set the nav selection to the row on menu open (or on `onOpenChange(true)`), or confirm in the walk and drop the claim.
- 🟡 `Enter` on the hover `MenuTrigger` bubbles to the sidebar handler. `SessionRow.tsx:234` lives inside the zone root, and `handleSidebarKeyDown` guards only INPUT/TEXTAREA/dialog/menu (`Sidebar.tsx:137-143`). A keyboard `Enter` on the focused trigger also fires `highlighted.click()` and opens the highlighted row. Reachable only when the trigger has focus (hover group is `hidden` otherwise, so low probability) → add `button` / `[aria-haspopup]` to the guard, or keep the stop on keydown.

### Nits

- `src/components/layout/TopBar.tsx:144-146` — `TabMenuShell` was inserted between the `///` doc comment and `pinnedChipTooltip`; the comment now documents the wrong function → move the component above the comment.
- `src/components/session/SessionRow.tsx:115-137`, `src/components/layout/TopBar.tsx:546-576` — `render={<div ...>}` / `<button ...>` bodies are not re-indented, so the diff reads as a re-wrap and the JSX nesting is hard to follow → extract the trigger element to a const or reformat.
- `src/components/session/SessionMenu.tsx:30` — `optionsRef.current = options` assigned during render; concurrent render can leave a stale ref. Move to a layout effect, or keep (the callbacks run only post-commit).
- `src/components/layout/TopBar.tsx:432-440` — `handleOpenBeside` calls `focusTerminalAfterMenu()` and `onClosed` (`:550`) calls it again right after, so the focus runs twice for `Open beside` → drop the call in `handleOpenBeside` (the click path needs it, the menu path does not).
- `src/components/ui/dropdown-menu.tsx:40` — `MenuItem` lacks `select-none` (`select.tsx` item has it); a drag over the items selects text → add it.

### Checked, no finding

- Base UI 1.4.1: `ContextMenuTrigger render` merges the render element ref and chains handlers (`useRenderElement.js:74-135`), so `rowRef`, the TopBar tab `draggable` and `onMouseDown` survive. A `MenuRoot` inside a `ContextMenuRoot` resolves to a standalone menu (`MenuRoot.js:56-83`, parent context defined). `finalFocus` accepts a function returning `false | HTMLElement` (`MenuPopup.d.ts:28`). `onOpenChangeComplete` is a `MenuRoot` prop forwarded by `ContextMenuRoot` (`...props`).
- `MenuTrigger` inside `TooltipTrigger render` is valid; the `onClick` stop prevents the row open.
- Menu roles, arrow nav, typeahead and Escape come from Base UI; trigger has `aria-label="Session actions"`.
- Surface matches §7.2/§7.5 (`rounded-md border-border bg-card shadow-lg`, `z-[60]`, `data-highlighted:bg-secondary`), mirrors `select.tsx` animation classes. `bg-card` vs select's `bg-popover` is deliberate per §7.5.
- Parity: plain click, `Enter`, digits, dblclick and the collapsed-sidebar plain click still call `activeSessionIdAtom` (`replaceFocusedPaneAction` is a thin wrapper, `panes.ts:51`); no-modifier `focused` path unchanged for one pane. `openPlacement` ignores `Ctrl+Shift/Alt/Meta`.
- Shortcuts use `event.code` in the sidebar (`Enter`/`NumpadEnter`); the modal keeps `e.key` like its neighbors. `Ctrl+Enter` yield: field and dialog owners unchanged, sidebar workspace row and non-sidebar zones still fullscreen. `AgentPickerModal`: every `Enter` branch (container, prelude input, env cwd/command, chips, remove/add shell) runs the beside check first; digits and dblclick stay `focused`.
- `docs/design.md` §7.2 and `docs/patterns.md` §1.6 updated; `docs/shortcuts.md` untouched on purpose (task 8.1).
- No WHAT comments added beyond the two WHY comments in `SessionMenu.tsx`; no voseo in UI copy (English).

### Only the manual walk can confirm

- Focus after close on WebKitGTK, per the invariant: row focus (no `:focus` ring on the row, only the nav highlight) after dismiss, `Move to tab`, refused `Open beside`, canceled `Delete`; the rename input keeps focus after `Rename` from both sidebar menus (microtask order vs `finalFocus: false`); TopBar menus always end in the terminal, including `Close tab` and dismiss.
- The `menuOpen` hover group: trigger keeps its box while the pointer is in the popup; no jump of the positioner; right-click also flips the group to `flex`.
- Right-click on the hover trigger itself (opens the context menu over the button menu?), long-press, `Menu` key / `Shift+F10` on a focused row (cursor position of the popup), `Ctrl+click` on a TopBar tab (no OS context menu on Linux).
- Tab drag still works after the `ContextMenuTrigger` wrap; middle-click close still works.
- Tooltip plus menu on the hover trigger (tooltip dismisses on open).
- `Ctrl+Enter` in the sidebar with a session row selected after `Alt+←`, after a workspace expand, and with a workspace row selected (fullscreen); `Ctrl+Enter` in the modal on the add-shell and remove-shell buttons; no-room toast text and fallback in the sidebar, TopBar and modal paths.
- Modal-menu inertness: terminal and panels do not receive keys while a menu is open (ties to the first Important).

### Verdict

PASS_WITH_NOTES. No blocking defect found by static review. The global dispatcher guard and the focus-vs-highlight drift are the two items worth fixing before the walk; the rest is cosmetic.

## Adversarial review

reviewer: adversarial · verdict: PASS_WITH_NOTES · reviewed_at: 2026-12-01 · scope: `git diff 5a861344..HEAD` (17 files, +756/-63), the delta spec, design.md (D1-D6, Revisions 1-3, focus invariant), `docs/patterns.md`, `docs/design.md`. Static review, no rendered app. The frontend review findings are not repeated here.

### Pass 1 — Bugs

- [Important] `src/hooks/useKeyboardShortcuts.ts:355-358` — The yield keys on `action.id === "fullscreen-terminal"`, not on the pressed combo. `fullscreen-terminal` is rebindable (it is not in `LOCKED_SHORTCUT_IDS`, `src/lib/keymap.ts:173`). With fullscreen rebound (for example to `F11` or `ctrl+shift+enter`), that key in the sidebar zone with a session row highlighted returns without `preventDefault` and without the handler. The sidebar branch (`src/components/layout/Sidebar.tsx:147-160`) matches only `Ctrl+Enter`, so the key does nothing. On main the rebound key toggles fullscreen from the sidebar. → Yield only when the event is `Ctrl+Enter` (`e.ctrlKey && (e.code === "Enter" || e.code === "NumpadEnter")` and no other modifier), or move the check into `ctrlEnterOwner` with the combo as input and add a test case for a rebound fullscreen key.
- [Important] `src/components/session/SessionRow.tsx:229-246` — The hover-button `MenuRoot` and its `SessionMenu` are React children of the row's `ContextMenuTrigger` (`:116-137`). Base UI binds the context menu through the React prop `onContextMenu` (`node_modules/@base-ui/react/esm/context-menu/trigger/ContextMenuTrigger.js:154`), and React events bubble through the portal. A right-click on an item of the open hover menu bubbles to the row trigger and opens the row's context menu on top of it. Both roots share `menu.rootProps`, so that second open runs `onOpenChange(true)` and clears the shared `pickedRef` (`SessionMenu.tsx:42`). This breaks "Keys inside the menu stay in the menu" (a click inside the open menu SHALL act only on the menu). The Revision 1 containment guards cover `click` and `keydown`, not `contextmenu`. → Stop `onContextMenu` propagation on the menu popup (`MenuContent`), or render the hover `MenuRoot` outside the `ContextMenuTrigger` element. Add the right-click-on-an-item check to walk 9.6.

### Pass 2 — Security

- No finding. Frontend only, no new IPC, no new input to a command.

### Pass 3 — Compliance (vs specs/**, design.md, implementation.md, project CLAUDE.md conventions)

- Spec conformance: every requirement and scenario has an implementing anchor and a test or walk step. No "not found" row.
  - The modifier picks the placement: `src/lib/sessionOpenIntent.ts:22`, `SessionRow.tsx:125-129`, `Sidebar.tsx:310-314`, `TopBar.tsx:559-563` · `sessionOpenIntent.test.ts:11`, `sessionPlacement.test.ts:61`, walk 9.3.
  - An open beside follows the pane open rules: `Sidebar.tsx:634-650` · `sessionPlacement.test.ts:76-89`, walk 9.3.
  - Ctrl+Enter opens the selected sidebar session beside: `useKeyboardShortcuts.ts:289-291,355-358`, `Sidebar.tsx:147-160,182-188` · `sessionOpenIntent.test.ts:24`, walk 9.3.
  - The new-session modal offers both placements: `AgentPickerModal.tsx:253-262,454,499,589,635,668,710` · `sessionPlacement.test.ts:91-107`, walk 9.4.
  - A new session created beside without room stays visible: `sessionPlacement.ts:34-43` · `sessionPlacement.test.ts:109-122`.
  - Session menu triggers: `SessionRow.tsx:116-137,229-246`, `TopBar.tsx:147-176` · walk 9.5.
  - Session menu items: `sessionOpenIntent.ts:36-53` · `sessionOpenIntent.test.ts:39-52`.
  - Keys inside the menu stay in the menu: `Sidebar.tsx:96,143`, `SessionRow.tsx:126` · walk 9.6 (see the second Important).
  - Focus after the sidebar menu closes: `SessionMenu.tsx:46-68` · walk 9.5.
  - Focus after the TopBar menu closes: `TopBar.tsx:432-435`, `SessionMenu.tsx:65-68` · walk 9.5.
  - Move a session from a pane to a tab: `sessionPlacement.ts:47-53` · `sessionPlacement.test.ts:124-145`, walk 9.8.
  - Keyboard moves reuse the pane shortcuts: no registry diff · task 9.7.
- Regressions vs main checked, no finding: plain click and `Enter` still go through `activeSessionIdAtom` (one pane unchanged); TopBar plain click, middle-click and drag handlers are kept on the rendered button; no path calls `start_claude_session` or `terminal_attach` again for a session already in a pane (`openPaneBeside` focuses the existing pane); the no-room path of `addAndPlaceSessionAction` never calls `openInNewPaneAction`, so one toast only; `Move to tab` keeps the tab because every pane session became a tab when its pane took focus (`TopBar.tsx:342-348`).

### Nits

- `docs/design.md:672` — The rule says a palette or menu row is `px-3 py-1.5`. §7.2 (`docs/design.md:697-698`) and `src/components/ui/dropdown-menu.tsx:42` use `px-2 py-1`. → Align the rule or the primitive, and move §7.2 out of "Open decisions & gaps" (`docs/design.md:676`), because it is now a resolved primitive.
- `src/components/layout/Sidebar.tsx:310-314` — A collapsed-icon `Ctrl+click` opens and focuses the new pane, but the zone stays `sidebar` and the keyboard stays on the icon. The expanded row path moves to the terminal (`:649-650`). → Set the zone to `terminal` and run `focusActive()` after a non-refused open, as `handleSessionClick` does.
- `src/stores/sessionPlacement.test.ts:92-98` — "A new session SHALL start fresh in both placements": only the `beside` case asserts the fresh set (`:105`), and walk 9.4 does not check `resume: null`. → Assert `freshSessionsAtom.has("s9")` in the focused case too.
- `src/stores/sessionPlacement.ts:16-19` — `openSessionAction` returns `"focused"` after a replace. In `OpenPaneResult` that value means "focused an existing pane". → Return a distinct value (for example `"replaced"`) or narrow the return type to `"no-room" | "ok"`.
- `src/components/layout/Sidebar.tsx:644-647` — The `continue` launch mode is written before the no-room return, so a refused open leaves an entry. No effect today (the default for a non-fresh session is `continue`, `src/lib/launchMode.ts:6`). → Write it after the no-room check.

### Harness entropy check

- Speculative abstractions: `MenuSeparator` is exported with no user (`dropdown-menu.tsx:52-60`); acceptable as part of the documented primitive. WHAT-comments: none added. New deps: none (`@base-ui/react` 1.4.1 already installed).

### Verdict

PASS_WITH_NOTES. Two Important items: the fullscreen yield swallows a rebound fullscreen key in the sidebar, and a right-click inside the hover menu opens a second menu through the React portal. Both have a small, local fix and should land before walks 9.3 and 9.6. Spec conformance is complete: every requirement maps to code and to a test or walk step.
