Linear: FRI-721

## Why

The toast library shows the action button only on hover and offers no close button, keyboard path or close callback. Base UI Toast covers all four (FRI-721).

## Scope

- One Nergal toast region replaces the current one, in the v0.6.0 release. The `sileo` package leaves; `motion` leaves with it.
- It builds on `@base-ui/react` 1.10.0, which a separate dependency step installs first.
- Every toast shows title, description, action and close button at all times.
- Undo toasts stay until the app ends their action.
- Keyboard access: F6, Tab, Escape. Keys pressed on a toast never reach the rest of the app.
- Recovery toasts get fixed titles and reset their file list when closed.
- **BREAKING** (visible behaviour): toasts without an id no longer replace each other, and titles are shown as written, without automatic capitals.

## Non-goals

- No new toast texts, promise toasts, new gestures or rebindable F6.
- F6 inside a native browser page does nothing.
- No change to desktop notifications or to the notification history popover.
- No change to the worktree and session-resume request cards.

## Decisions

User (2026-12-22):

- Base UI Toast replaces Sileo in v0.6.0.
- `sileo` and `motion` leave the dependencies.
- Every necessary test is made.
- Nothing is left inconsistent.

Orchestrator defaults, settled for this change:

- One facade module owns toasts. Only it and the toast region component import the library, because the component needs the library parts.
- The list is flat and always expanded. The position stays as today, bottom-left while a browser page is visible.
- A toast with an action or without expiry is never removed by the limit.
- Compact look with the theme tokens. A short CSS keyframe entry that respects reduced motion.
- Undo toasts have no library timer. The countdown number is hidden from assistive technology.
- Closing a recovery toast resets its file count (closes finding ADV1-3). Its title returns to `Unsaved text recovered`.
- Agent-initiated toasts never take keyboard focus. F6 reaches the region only while a toast exists.
- One shared fake of the facade replaces the separate library mocks. No test asserts library internals.

Planner additions:

- At most 3 transient toasts show (no action, finite duration). Reason: toasts no longer share one slot.
- Every toast reaches the notification history unless it opts out. Delete toasts and the agent-access error start to appear there.
- Closing the failed-copy toast resets its list, never the saved texts. Reason: dropping them loses data.

Code review round 1 (orchestrator, 2026-12-22):

- A drag never closes a toast: the library's swipe is off. Reason: it dropped an Undo or `Copy text` by accident.
- Deleting a session ends its pending close. Reason: toasts no longer share a slot, so its Undo stayed and restored nothing.

Review round 1 (orchestrator):

- A key pressed with focus in the region acts only on the toast.
- F6 is ignored while a modal dialog is open.
- Toasts may wait while a native browser page holds the focus.

## Capabilities

- New: `toast-notifications`.
- Modified: `tab-system` (recovery toasts).
- Unchanged: `live-preview-browser` (toast position rule stays true). Seven other specs name "Sileo toast"; a wording-only task renames it.

## Risk

risk_tier: critical — data loss. The change rewrites the state that lists and keeps the user's unsaved text (recovery toasts), which the exit retries read. It also adds one app-wide key guard and needs a UI library bump under every menu and dialog. No auth, secrets, IPC, capability or schema change; `Copy text` keeps its current clipboard write.
