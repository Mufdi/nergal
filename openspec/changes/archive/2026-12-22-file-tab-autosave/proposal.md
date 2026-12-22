Linear: FRI-712

## Why

An edit in a file tab is lost when the user shows another tab, another panel or another session before pressing Ctrl+S. Nothing tells the user.

## Scope

- A file tab saves by itself, shortly after the last change and whenever the tab is hidden or closed.
- A save never overwrites a version that someone else, usually an agent, wrote meanwhile. The user then picks one of the two versions.
- A tab without pending changes follows the file when an agent changes it.
- When a save cannot finish, the text stays in the tab, and closing the tab asks first.
- A save keeps the line endings of the file.
- Text that could not be saved when the app quits, restarts or the session closes goes to a recovery copy.

## Non-goals

- The editor does not merge two versions.
- A visible clean tab follows only changes that agents report as file edits. An edit made through a shell command shows when the tab shows again.
- Undo history does not survive hiding the tab.
- Plan, spec, note and conflict editors do not change.

## Decisions

- File tabs autosave every change (user, 2026-12-22). This replaces the earlier idea of keeping unsaved edits and asking on close.
- The bug is fixed before the v0.6.0 release (user, 2026-12-22).
- A conflict pauses the autosave and keeps the user's text, as the scratchpad does. Default taken from the existing pattern, open to the user's veto.
- Unsaved text that a quit, a restart or a session close would lose goes to a recovery copy outside the repository; the exit is not held (user, 2026-12-22).
- An agent close of a tab with unsaved changes keeps its rule: refused with `tab_dirty`, unless it carries `discard=true` (user, 2026-12-22).

## Capabilities

- `tab-system` (modified): autosave, conflicts, the unsaved indicator and the close dialog.
- `session-fs-access` (modified): the editor save is confined to the session root.

## Risk

risk_tier: critical — the app now writes the user's source files without an explicit command, while agents write the same files. A wrong rule loses work. The clipboard write happens only when the user presses the button, with the user's own text.
