# Plan: toast-location

## Decisions

1. **One fixed container holds the toast region and the card.** `Toaster` becomes the container and takes the card as children. Alternative: two fixed elements with an offset measured from the card height. It needs observers and can lag one frame.
2. **Only classes change with the corner.** The DOM order is region, then card. Bottom corners use `flex-col`, top corners `flex-col-reverse`. Alternative: swap the children, which can remount the card and lose its draft.
3. **The card sits at the window edge.** It is persistent and needs an answer, so toasts that come and go do not move it. Alternative: toasts at the edge.
4. **Toasts keep "newest at the bottom" in every corner.** Alternative: newest nearest the edge at the top. It changes the Tab order and the scroll anchor for little gain.
5. **One height limit for the four corners: the window minus 56 px** (44 px for the top bar and its gap, 12 px at the bottom). Alternative: one limit per corner. A tall bottom stack would then cover the top bar buttons.
6. **The toast level is `z-[60]`, above dialogs; the request card is `z-[59]`, and 49 while a dialog is open.** The user chose the card visible behind the dialog over hiding it. So the stack has no level of its own. A modal dialog closes only on its own backdrop, so no dialog code changes. The which-key hint and tooltips move to `z-[70]`, so a toast or the card never hides them.
7. **No automatic move away from a page.** A page docked on the chosen side covers the notices. The field help says so. Alternative: flip the side, which overrides the user's choice.
8. **Frontend-owned strings in the config, checked where they are read.** Alternative: a Rust enum, where one typo makes the whole config unreadable. Not backend-owned: Settings saves them.
9. **Keep `toasterPosition` and widen it.** Existing tests call it with one argument. `besideDock` goes away with its test: the card no longer picks its own side.

## Verified codebase facts

- The side comes from the visible page count (`src/lib/browser/besideDock.ts:3-9`, `src/lib/browser/toasterPosition.ts:5-7`).
- The region is `fixed bottom-3 z-50` (`src/components/ui/toaster.tsx:44-47`). Its mouse-down prevents focus moves (`src/components/ui/toaster.tsx:48-49`).
- `Toaster` must stay the parent of the provider, for queued toasts (`src/components/ui/toaster.tsx:17-28`).
- The card is `fixed bottom-3 z-[60]` with `max-h-[80vh]` (`src/components/worktree/WorktreeGate.tsx:398`). Its draft is component state (`src/components/worktree/WorktreeGate.tsx:193-199`).
- `Toaster` mounts in `src/components/layout/Workspace.tsx:469`, the card in `src/App.tsx:326`.
- The top bar is `h-8` (`src/components/layout/TopBar.tsx:464`), and the window has no native decorations (`src-tauri/tauri.conf.json:25`), so a top stack must start below it.
- Dialog backdrop and popup are `z-50` (`src/components/ui/dialog.tsx:34`, `src/components/ui/dialog.tsx:60`). Floating panels reach 56 (`src/components/floating/QuickCapturePanel.tsx:119`). Menus and selects use `z-[60]` and mount later, so they stay above (`src/components/ui/select.tsx:88`).
- Base UI 1.10: a modal dialog's `outsidePress` is true only for its own backdrop or popup (`dialog/root/useDialogRoot.js` of the installed package). Its `markOthers` sets `aria-hidden` and a marker, not `inert`. A toast above the backdrop is clickable and does not close the dialog.
- F6 stays blocked while a modal is open (`src/lib/toastKeyGuard.ts:13`).
- `browserChildVisibleAtom` is the page count (`src/stores/browser.ts:108`).
- `save_config` merges every key that is not in the backend-owned list (`src-tauri/src/commands/config_misc.rs:21-29`). Defaults live in `Config::default` (`src-tauri/src/config.rs:523-560`).
- Agent settings are one list; `key` with `Enum` rejects other values (`src-tauri/src/ctl/commands/settable.rs:95-111`). A test fails on an unclassified config field (`src-tauri/src/ctl/commands/settings_tests.rs:229-236`).
- `NotificationsSection` receives `config` and `setConfig`, the live config atom (`src/components/settings/SettingsPanel.tsx:2126-2132`). Save writes the changed keys (`src/components/settings/SettingsPanel.tsx:3356-3362`).
- The harness renders `Toaster` alone (`src/test/toastHarness.ts:61-84`). `side()` expects `left-*` or `right-*` on the region or an ancestor (`src/components/ui/toaster.test.ts:50-59`).
- The region's limit today is `max-h-[calc(100vh-1.5rem)]` (`src/components/ui/toaster.tsx:45`). Its viewport is a reversed column, so the newest toast is in view without a scroll (`src/components/ui/toaster.tsx:55-58`).
- The minimum window height is 600 px (`src-tauri/tauri.conf.json:24`).
- `Select` shows its placeholder for a value that is not an option (`src/components/ui/select.tsx:77-80`).
- The autosave tests mount the real `App` with `Workspace` and `WorktreeGate` mocked (`src/test/autosaveMocks.ts:67-68`) and with a toast manager that is an empty object (`src/test/fakeToast.ts:77`). A real `Toaster` in that tree throws in its provider effect.

## Execution order

1. `src-tauri/src/config.rs`: `notice_corner` and `notice_corner_browser`, strings with serde defaults, also in `Default`. `settable.rs`: two `Enum` keys, not destructive, plain route. Test in a new `src-tauri/src/ctl/commands/notice_corner_tests.rs`.
2. `src/lib/types.ts`: both fields optional, so existing `Config` fixtures still compile. `src/lib/browser/toasterPosition.ts`: four values; arguments are the page count and the two settings.
3. `src/components/ui/toaster.tsx`: the container gets the corner (`bottom-3` or `top-11`, `left-3` or `right-3`), `max-h-[calc(100vh-3.5rem)]` in every corner, column direction, items aligned to the side and `pointer-events-none`. The region is no longer fixed; it loses its own `max-h` and gets `pointer-events-auto`, `min-h-0`, so it shrinks and does not grow. The level stays `z-50` until task 4.2 raises it to `z-[60]`, so its Red test is seen failing first. No gap on the container: the region stays mounted when empty.
4. New `src/components/notices/NoticeStack.tsx`: reads the atoms, renders `Toaster` with `WorktreeGate` inside. `App.tsx` mounts it instead of the card; `Workspace.tsx` drops its `Toaster`. The test-writer mocks `NoticeStack` in `src/test/autosaveMocks.ts`, next to the other two, so the `App` tests never reach the error boundary.
5. `WorktreeGate.tsx`: remove `fixed`, the side, `bottom-3` and `z-[60]`; add `shrink-0`. Delete `besideDock.ts` and its test.
6. New `src/components/settings/NoticeCornerFields.tsx`, rendered inside `NotificationsSection` with two `Select`s labelled `Toasts and requests` and `While a browser page is visible` (options `Top left`, `Top right`, `Bottom left`, `Bottom right`). Help text: "The first corner shows at once and is kept only after Save. A browser page covers anything drawn over it." Each field shows the corner that the position helper resolves, not the raw stored value. Add "corner toast position" to the section keywords.
7. Docs: `docs/patterns.md:713-714` and the region row of `docs/design.md:751` describe the two settings, the shared stack, its limit and its level.

Risk: a small window with a tall card leaves little room for toasts; they scroll. The walk checks it.

Other branches: `ui-fixes` and `fri-756` edit `SettingsPanel.tsx`; `fri-756` also edits `config.rs` and `Workspace.tsx`. The edits here are a few lines each.

## Builder coordination

One builder.
