Linear: FRI-669

## Why

Closing a session tab starts a 5 s soft-close window with an "Undo" toast. Only "Undo" cancels the window. When the user reopens the same session another way within those 5 s (sidebar, tab or pane), the finalize timer still runs. It kills the PTY the reopened session is showing and removes its terminal, so the pane stays empty. The FRI-658 walk hit this on 2026-12-08.

## What Changes

- Finalize skips a session that is open again in a tab or a pane. It drops the pending close, clears the timer and dismisses the toast. It does not destroy the terminal or prune the session's state.
- A reopen drops the pending close at once: timer cleared, toast dismissed. Reopen-last then restores the previous close.
- Closing a session again replaces its pending close.
- The "Undo" button names its binding, `Undo (Ctrl+Shift+T)` by default (user decision 2026-12-08, instead of a Ctrl+Z binding: Ctrl+Z is SIGTSTP in the terminal and undo in editors).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `tab-system`: "Session-scoped state is reclaimed on permanent close" gains the rule that a session open again in a tab or a pane is not destroyed by its pending close.

## Impact

- `src/stores/sessionTabs.ts` (`finalizeSessionCloseAction`, `undoSessionCloseAction`).
- Tests in `src/stores/`. No backend change.
