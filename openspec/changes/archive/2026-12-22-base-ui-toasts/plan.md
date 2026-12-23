# Plan: base-ui-toasts

Library anchors are relative to the package root of `@base-ui/react@1.10.0` (read from its npm tarball). That version is installed. If another version lands, re-check the library anchors.

## Decisions

- **Facade over a library manager.** `src/stores/toast.ts` creates the toast manager and exports it with the facade calls. Alternative: our own list atom feeding the region. It lost: we would rewrite timers, pause and focus handling.
- **Own cap, library limit off.** The provider gets `limit={Infinity}`; the facade closes the oldest transient toast past 3. Alternative: the library limit. It lost: it marks the oldest toast inert by age only (`toast/store.mjs:159`), Undo included.
- **Root is `role="group"`.** Alternative: teach `hasOpenDialog` and the overlay scan to skip toasts. It lost: every later `[role="dialog"]` query would need the same exception.
- **Region rendered in place, without portal**, `z-50` as today. Dialog portals are appended to `body` after the app root, so they paint above, as today.
- **Failed copies: a second set.** `offered` holds the keys the toast lists; `failed` keeps every text for the exit. Alternative: clear `failed` on close. It lost: data loss.
- **One key guard for the region.** `src/lib/toastKeyGuard.ts` adds a `keydown` listener on `window`, capture phase, installed in `main.tsx` before React renders, so it runs before every app listener. For a target inside `[data-toast-region]` it calls `stopImmediatePropagation`. Native defaults still run (Tab moves, Enter and Space press the button). Alternative: move `focusZoneAtom` away from the panel while the region has focus. It lost: several handlers ignore the zone (Escape in floating panels and zen mode, dialog handlers, the global dispatcher). Alternative: a shared predicate in each handler. It lost: about 45 files, and the next handler forgets it.
- **One way out of the region.** `leaveToastRegion()` in the guard module: focus the recorded element; if the focus is still not on it (detached, hidden, disabled), blur, then call `focusTerminalZone` when `hasActiveTerminal()` is true and no zen view or dialog is open. Alternative: rely on the library's return and focus guards. It lost: with no target, or a removed one, the focus stays in the region and every shortcut stays blocked.
- **A close of the focused toast is captured before the library moves focus.** The capture point is the library `onClose`, which runs while the focus has not moved yet (`toast/store.mjs:239`, focus handling at `:242`). The facade's `onClose` wrapper first calls `noteToastClosing()`: if `document.activeElement` is inside `[data-toast-region]`, it sets a pending mark and queues `settleToastFocus()` as a microtask. `settleToastFocus()` consumes the mark. It does nothing when the focus is in a toast the facade still lists as open, or on the region itself while `hasToasts()`; else it calls `leaveToastRegion()`, over whatever the library did (stale `pointerFocusOrigin`, blur, or nothing). The action path calls it directly between close and callback, so it never undoes a focus move of the callback. Alternative: read the focus after the close. It lost: the library has already moved or dropped it.
- **Zen views are marked, not guessed.** The three carry `data-zen-view`; F6 is blocked by `[data-slot="dialog-content"], [role="dialog"]:not([data-zen-view])`. Alternative: `aria-modal="true"`. It lost: `VaultNoteFinder` is a real dialog without it.
- **No pointer focus in the region.** The wrapper with `data-toast-region`, which contains the scroll container, calls `preventDefault` on every `mousedown`: toasts, buttons, gaps, padding and scrollbar track. Every button closes its toast, so none needs focus. A check in WebKitGTK 2.50.4 (offscreen view, synthesized events) showed that thumb drag and track press still scroll with the default prevented, and that without it a press on the track, padding or a gap focuses the scroll container. Text in a toast cannot be selected with the mouse. Alternative: toggle the countdown only for keyboard focus. It lost: shortcuts would still be blocked.
- **Keyboard pause by duration toggle.** While focus is in the region the facade updates each finite toast to `timeout: 0`, and back on leave. Alternative: the library focus pause. It lost: it needs `:focus-visible`. Alternative: our own timers. It lost: more code for one difference (remaining time against full time).
- **Window blur keeps the library pause.** No public call resumes timers while the library considers the window unfocused, so the native-page case is accepted.
- **`literalTitle` is removed.** Nothing capitalizes titles any more. `fill` leaves with it.

## Facade contract

- `Toast`: `id?`, `message`, `description?` (React node), `type`, `action?`, `duration?` (`null` = until closed), `onClose?`, `skipHistory?`, `historyDescription?` (history text when `description` is not a string).
- `toastsAtom` write returns the id. The facade assigns `toast-<n>` when the caller gives none.
- Raising a live id focuses the toast root (`[data-toast-id]`) first only when the focus is on its action button and the new toast has no action. In every other case the focus is not touched: root, close button and a kept action button stay mounted, so they are never keyed by content.
- Also exported: `dismissToast(id)`, `hasToasts()`, `setToasterReady(ready)`, `setRegionFocused(focused)`, `toastManager`.
- The facade keeps each live toast's duration and always passes an explicit `timeout`: its duration, or 6000, or 0 when until closed or when the region has focus (also for a toast added then).
- `onClose` runs once when a toast closes by any route except its action button and except replacement by the same id.
- Action press: close, then `settleToastFocus()`, then run the callback. So focus is returned before the callback moves it, and `onClose` cannot clear data the callback reads.
- History mirroring is one function in `src/stores/notifications.ts`, used by the facade and by the test fake.

## Verified codebase facts (do not re-assume)

- App keydown listeners that the guard must precede sit on `window` or `document`, capture or bubble, and register at runtime: `src/hooks/useKeyboardShortcuts.ts`, `src/hooks/useConflictResolution.ts`, `src/stores/layoutPersistence.ts`, `src/components/git/` (FilesChip, StashesChip, BranchesChip, PrsChip, HistoryChip, ChipStrip, PrViewer, ShipDialog, ConflictsPanel), `linear/`, `clickup/`, `floating/FloatingPanel.tsx`, `zen/ZenMode.tsx`, `layout/` (Sidebar, RightPanel, StatusBar), `settings/`, `plan/`, `spec/`, `files/`, `search/`, `command/`, `obsidian/`, `worktree/`, `crosssession/`, `agentactivity/`, `activity/`. Many are gated by zone or by nothing, not by target (`src/components/git/chips/StashesChip.tsx:189`, `FilesChip.tsx:208`, `src/components/linear/LinearPanel.tsx:798`).
- The only listener that may register before the guard is the terminal's link-hover one, which only repaints: `src/components/terminal/terminalService.ts:285`. No app `keyup` handler acts on focus outside its own element.
- `src/main.tsx` renders React at one place, so an install call above it runs first.
- The dialog-open selector also matches the three zen views, which have no focus trap: `src/lib/dialogOpen.ts:3`, `src/components/zen/ZenMode.tsx:155`, `:166`, `:199`. The confirm dialog uses the dialog component, `VaultSearchModal` and `VaultNoteFinder` use `role="dialog"`: `src/components/ui/ConfirmHost.tsx:85`, `src/components/search/VaultSearchModal.tsx:215`, `src/components/obsidian/VaultNoteFinder.tsx:189`.
- `focusTerminalZone` sets the zone and focuses the active terminal in the next frame: `src/lib/focusTerminalZone.ts:5`. `focusActive` focuses `activeEntry("center")`, the entry of the focused pane, a free shell pane included (`src/components/terminal/terminalService.ts:449`, `:454`, `:959`, `src/lib/paneLayout.ts:68`). Export `hasActiveTerminal()` as `activeEntry("center") !== undefined`. Do not use `hasTerminal(activeSessionId)` (`terminalService.ts:985`): the session id skips shell panes (`paneLayout.ts:64`).
- The library records its return target only on F6, skips a `body` target by blurring, and does nothing for a detached one: `toast/viewport/ToastViewport.mjs:72`, `toast/store.mjs:11`.
- When the focused toast closes and it does not match `:focus-visible`, the library returns to the origin recorded at the last `pointerdown` in the region, even if the toast was reached later with F6 (`toast/store.mjs:330`, `:396`, `toast/viewport/ToastViewport.mjs:166`). The library answers "matching" without asking the element when its user agent flag names jsdom or HappyDOM (`utils/popups/element.mjs:63`), a flag computed once at import. So a test that needs "no visible ring" does both: set `navigator.userAgent` to a WebKit string inside `vi.hoisted` (before the library is imported), and stub `Element.prototype.matches` to answer false for `:focus-visible` (happy-dom matches it on any focused element). Checked with a throwaway test on the installed versions. "An earlier pointer press does not decide where a closed toast returns the focus" must fail when `settleToastFocus()` does nothing.
- The library focus guard sends focus from the region to the first toast in store order, newest first, and the end guard leaves the region: `toast/viewport/ToastViewport.mjs:99`, `toast/store.mjs:159`.
- The library pauses all timers on window blur and resumes on window focus: `toast/viewport/ToastViewport.mjs:79`. Whether WebKitGTK fires that blur when a native page takes focus is not provable from source. Walk it.
- An update with its own `timeout` reschedules the timer, and `timeout: 0` clears it: `toast/store.mjs:210`.
- Today: one facade plus four direct users. `src/stores/toast.ts:38`, `src/stores/sessionTabs.ts:135`, `src/stores/pendingDeletes.ts:139`, `src/components/browser/BrowserToolbar.tsx:348`, region at `src/components/layout/Workspace.tsx:469`.
- The default duration before this change was 6000 ms (Sileo 0.1.5, removed by this change).
- `motion` is not a direct dependency; `package.json:61` lists only `sileo`.
- Position helper: `src/lib/browser/toasterPosition.ts:5`.
- `finalizeSessionCloseAction` does not dismiss on its normal path: `src/stores/sessionTabs.ts:245`. It dismisses only for a reopened session (`:229`). It may wait for file copies first, and Undo works during that wait.
- Delete finalize already dismisses: `src/stores/pendingDeletes.ts:230`, `:338`. It runs 2 s after the countdown reaches 0 (`:25`, `:28`), so the toast shows `0s` and Undo still works.
- `dialogOpen.ts` treats any `[role="dialog"]` as an open dialog: `src/lib/dialogOpen.ts:3`. The overlay scan too: `src/lib/browser/overlayBlock.ts:11`.
- Bare Tab outside text fields is swallowed unless an ancestor has `data-native-tab`: `src/hooks/tabRoute.ts:3`, `:16`.
- The terminal keydown handler calls `preventDefault` unless `shouldPassThrough` answers true: `src/components/terminal/terminalService.ts:1196`, `src/components/terminal/passThrough.ts:3`.
- The library F6 listener ignores a prevented event and exists only while a toast exists: `toast/viewport/ToastViewport.mjs:67`, `:97`. So F6 needs the pass-through, only for `hasToasts()` and no modifiers.
- F6 is bound nowhere in Nergal (`src/lib/keymap.ts:18` only labels it). A user binding on F6 wins outside the region, where the dispatcher captures first; inside the region the guard wins.
- Library root defaults to `role: "dialog"` and `aria-modal: false`, and caller props win: `toast/root/ToastRoot.mjs:362`, `:364`, `:406`. Pass `role="group"` and `aria-modal={undefined}`.
- Library close button sets `aria-hidden` while the list is not hovered; caller props win: `toast/close/ToastClose.mjs:44`, `:54`. Pass `aria-hidden={false}`.
- Adding an existing id merges over the old toast: `toast/store.mjs:193`. The facade passes every key each time, also as `undefined`.
- `timeout: 0` means no timer; `undefined` means the provider default, 5000 ms unless set: `toast/provider/ToastProvider.mjs:20`. Set the provider to 6000.
- Events emitted before the provider subscribes are lost: `toast/createToastManager.mjs:8`, `toast/provider/ToastProvider.mjs:38`. The facade queues until `setToasterReady(true)`, called from an effect of the component that renders the provider (child effects run first).
- `onClose` of the library fires on every close: `toast/store.mjs:239`.
- The library focus pause needs `:focus-visible` (`toast/viewport/ToastViewport.mjs:179`), which WebKitGTK may not match after script focus. Rings use `:focus` (pitfalls).
- Never use `priority: "high"` (focusable but `aria-hidden`, `toast/root/ToastRoot.mjs:362`).
- Base UI changes 1.4.1 to 1.10.0 that touch our surfaces (library changelog, v1.10.0: popup keys now reach document listeners #6426, Escape closes only the top layer #5992, presses in later layers ignored #6108, `aria-live="off"` hidden outside modals #6312). The two marked breaking changes are in OTP Field, which Nergal does not use. The `date-fns` peer entries of the library are optional.

## Flow

```mermaid
flowchart LR
  C[callers] --> F[toast facade]
  F -->|history| H[notification history]
  F -->|not ready| Q[queue]
  Q -->|ready| M[manager]
  F --> M
  M --> R[toast region]
  R -->|close, action| F
```

## Execution order

1. `package.json`, lockfile: check `@base-ui/react` is 1.10.0, remove `sileo`, check the lockfile has no `sileo` or `motion`.
2. `src/stores/toast.ts`, `src/stores/notifications.ts`: the contract above.
3. New `src/components/ui/toaster.tsx` (`Toaster({ position })`): provider, viewport wrapped in an element with `data-native-tab` and `data-toast-region`, one root per toast with its id in `data-toast-id`, `lucide-react` type icons (green-500, `--destructive`, `--primary`). Render in store order (newest first in the DOM) inside `flex-col-reverse`, so the newest sits at the bottom and is visible at the initial scroll position; `max-height` with scroll, no pointer capture when empty. The wrapper reports focus in and out to `setRegionFocused`, and re-checks `contains(document.activeElement)` when the toast list changes (WebKitGTK may skip blur).
3b. New `src/lib/toastKeyGuard.ts`, exporting `installToastKeyGuard(): () => void` (the return removes every listener), `leaveToastRegion()`, `noteToastClosing()` and `settleToastFocus()`. `main.tsx` installs it before React renders; tests install it before their panel handler and call the cleanup.
   - Capture, target inside the region: stop every `keydown`. Escape dismisses the focused toast by `data-toast-id`, and on the region itself leaves. F6 without modifiers, Shift+Tab on the region or the first toast, and Tab on the last button leave (`preventDefault`; buttons and toasts are read from the DOM, the library's guard spans excluded). `preventDefault` also for every other key except Tab, Enter, Space, arrows, Page, Home, End and Ctrl/Meta+C.
   - Capture, F6 without modifiers outside the region: record `document.activeElement` as the return target (none for `body`).
   - `focusin` into the region with a non-null outside `relatedTarget` records it. A null `relatedTarget` records and erases nothing.
   - Bubble, outside the region: `preventDefault` on F6 with any modifier, and on F6 while a real dialog is open. Bubble phase, so the terminal and the dispatcher have already handled the key; installed first, so it precedes the library listener.
4. `src/styles/globals.css`: drop the `sileo` import and `--sileo-state-*`; add entry and exit keyframes inside `prefers-reduced-motion: no-preference`. No two-frame transitions (WebKitGTK).
4b. `ZenMode.tsx`: `data-zen-view` on the three views.
5. `Workspace.tsx`, `BrowserToolbar.tsx`, `pendingDeletes.ts`, `sessionTabs.ts`: use the facade. Undo toasts: `duration: null`, `historyDescription` = name. In `sessionTabs.ts`, dismiss just before the destroy, and dismiss the old toast when a close replaces one. `CountdownLabel`: visible span `aria-hidden`, plus a screen-reader-only sentence with the full seconds.
6. `fileRecovery.ts`: fixed titles, `N files: ` descriptions, `onClose` resets, `offered` set (`dropFailedCopy` removes from both).
7. `agentActivity.ts`, `codexUpdateNotice.ts`: remove `literalTitle`.
8. `passThrough.ts`: the F6 case.
9. `index.html` comment; `docs/design.md` §7.3 and the dependency table; `docs/patterns.md` §16; `docs/shortcuts.md` (F6); `CHANGELOG.md`.

Risks: the WebKitGTK scroll check ran in an offscreen view, not in the app, so the walk repeats it with 8 toasts (drag, track press, wheel, focus). The Base UI bump changes menus and dialogs; walk every one. A toast pressed while a dialog is open may close the dialog; compare with v0.5.0 before calling it a regression.

## Builder coordination

- **Test-writer** also owns every autosave test (`src/components/editor/autosave*.test.ts`) and its helpers (`src/test/autosaveMocks.ts`, `autosaveWorld.ts`, `fakeFileBackend.ts`): mock, recorded toast shape and new titles, in one pass, before the build.
- **Test-writer** writes `src/test/fakeToast.ts` and the Red tests first. The fake replaces the whole facade: same exports, records each `Toast`, records dismissals, offers "press action" and "close" helpers, mirrors history with the shared function. It keeps its records on `globalThis`, so they survive `vi.resetModules()` (the autosave tests re-import the app on each launch, `src/test/autosaveMocks.ts:78`).
- **Builder P** owns every production, style, package and doc file of the execution order.
- **Builder M** owns the other existing `*.test.*` files with `vi.mock("sileo"`, and nothing the test-writer owns: no autosave test or helper, not `toast.test.ts`, not `codexUpdateNotice.test.ts`, no new Red test. M changes mocks and expected texts, never what a test proves. No shared file with P.
- P and M meet only at the facade contract. M's tests stay red until P lands.
- Component tests use happy-dom with `createRoot` (no testing library) and assert roles, names and text, never library attributes. happy-dom runs no default actions: a keyboard test asserts the event was not prevented, then clicks the focused button, and asserts Tab order by DOM order. The walk covers the real keys.
