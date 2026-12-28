---
type: review
feature: toast-location
reviewer: adversarial
reviewed_at: 2026-12-26T09:15:00
verdict: FAIL
---

# Review — toast-location

## Diff scope

- Files changed: 16 tracked (+84 / -70 against 5679e98c, tasks.md included), 5 new source or test files

Method: the real `NoticeStack`, `WorktreeGate`, `SettingsPanel` and `WhichKeyPopover` ran in headless Chromium from a copy of the worktree, with the app CSS and a stubbed Tauri bridge, at 1200x800 and 800x600. The related vitest folders ran in the same copy: 429 tests pass; 7 `src/lib/browser` files did not load there, because the copy cannot import the raw scripts under `src-tauri`. NOT run: any Rust test (cargo is reserved), `tsc`, and the app in WebKitGTK with a native browser page.

## Pass 1 — Bugs

- [Important] `src/components/ui/toaster.tsx:29` — Reproduced, new in this change. Toasts now cover the which-key hint. The hint is also `z-[60]` (`src/components/command/WhichKeyPopover.tsx:50`, `:81`) and comes earlier in the DOM, so the stack wins. Input: `notice_corner` = `bottom-left`, 1 toast with an action, press the leader. Result at 1200x800 and at 800x600: the rows "Expand active panel to Zen" and "Open in IDE" are hidden; with 2 toasts 5 rows, with 3 toasts 9 rows. At the default `bottom-right`, 3 such toasts hide "Add Workspace" and "Clear Completed Tasks". With the stack forced back to level 50, 0 rows are hidden in all these cases. Plan decision 6 checked dialogs, floating panels, menus and selects, not this hint → raise both which-key wrappers above the stack (for example `z-[70]`) and add a level test for them; this also stops the request card from covering the hint, which it already did before. plan-covered: no
- [Nit] `src/components/ui/toaster.tsx:29` — Reproduced, follows from the approved decision "toasts above dialogs". At 1200x800 with the default corner, 2 toasts with an action cover the center of the `Save` button of Settings; at 800x600 they cover `Cancel` and `Save`. With `top-right` at 1200x800 they cover the dialog's close button. 1 or 2 plain toasts at 1200x800 do not cover `Save`. Ctrl+Enter and Escape are the keyboard ways out → no code change needed; show it to the user in walk W2.
- [Nit] `src/components/ui/toaster.tsx:29` — Read, not reproduced. Tooltips are `z-50` (`src/components/ui/tooltip.tsx:49`) and mount in a later portal, so they used to show over a toast and now go under it. Input: `notice_corner` = `top-right`, 1 toast, hover a top bar button at the right: its tooltip opens downward into the area of the stack → accept on record, or raise the tooltip level together with the which-key fix.

## Pass 2 — Security

- No finding. The two keys accept only the four corners through agent control (`settable.rs:95-103`), and any other stored value resolves to a default before it reaches a class name (`toasterPosition.ts:13`).

## Pass 3 — Compliance

- [Nit] `src/components/settings/NoticeCornerFields.tsx:47` — Partly reproduced. A chosen corner moves the stack at once, and closing Settings with Escape keeps it moved without saving, so it goes back at the next start. "Save to keep" says this only in part, and the field right above it says "Applies immediately". This is the existing draft behaviour of Settings. Read only: Settings hides a page it overlaps, so the page count is 0 and the second field then shows no preview → say "Shown at once, kept only after Save", and that the second corner shows after Settings closes.
- [Nit] `src/test/autosaveMocks.ts:68` — The `WorktreeGate` mock has no use left: only `NoticeStack` imports that component, and line 69 mocks `NoticeStack` → remove line 68.

Requirements and their implementing path:

- [x] React overlays hide the page (modified part: the corner of toasts and card) — `NoticeStack.tsx:9-15`, `toasterPosition.ts:5-14`; the scan is unchanged
- [x] The region stays clear of the browser page and is not a dialog — `toasterPosition.ts:10-13`, `toaster.tsx:78-79` (role)
- [x] The user chooses the corner — `config.rs:271-274`, `config.rs:575-576`, `settable.rs:102-103`, `NoticeCornerFields.tsx:20-36`, `SettingsPanel.tsx:2167`, `toaster.tsx:31` (44 px from the top)
- [x] Toasts and the request card never cover each other — `toaster.tsx:27-37`, `toaster.tsx:56`, `WorktreeGate.tsx:395`
- [x] Toasts show above dialogs — `toaster.tsx:29`, `toaster.tsx:58` (the press keeps the focus)

Checked and correct:

- Stack limits: with 5 toasts and a very long request, the stack spans 44 to 788 px at 1200x800 and 44 to 588 px at 800x600, in `bottom-right` and `top-left`. The card keeps its height, the newest toast is whole, nothing overlaps.
- Clicks: a click in the empty area beside the toasts, above a wider card, reaches the element underneath.
- Dialogs: a click on `Undo` over Settings runs the action once, Settings stays open and keeps the focus.
- Keyboard: from `bottom-right` and `top-left`, F6 enters the region, Escape closes the toast and the focus returns to where it was.
- Card in edit mode at 800x600: the permission menu is whole and clickable in both corners.
- Layers, read only: zen (40), quake (45) and the fullscreen terminal (48) are below the stack. Scratchpad (55) and quick capture (56) used to cover toasts and are now below them, as the plan states.
- Agent write against an unsaved choice, read only: the agent's new value wins in the window and in the baseline (`configMerge.ts:31-39`), so a later Save does not undo it.
- Old config file, read only: both keys have serde defaults.
- Docs: `docs/design.md` and `docs/patterns.md` match the code; no reference to the deleted helper is left in `src`, `docs` or the main specs.

## Harness entropy check

- Speculative abstractions? · WHAT-comments? · New deps without user confirm? → no

## Verdict

FAIL — One Important finding: raising the stack to level 60 ties it with the which-key hint, and toasts now hide shortcut rows that they did not hide before. The fix is small. Everything else in the delta specs has code, and the geometry, clicks, focus and dialog behaviour held in a rendered probe. Tasks 7.1 to 7.7 (gates and walks) are still open.
