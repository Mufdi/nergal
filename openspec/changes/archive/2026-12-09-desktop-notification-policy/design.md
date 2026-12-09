## Context

`src/lib/notifications.ts` exposes `notify(title, body)`: it checks `getCurrentWindow().isFocused()` and calls the `send_notification` command. `src/stores/hooks.ts` calls it from seven places (Stop, task completed, plan ready, question, permission denied, attention, background agent). The backend Linear poller (`src-tauri/src/linear/mod.rs:1717`) and ClickUp poller (`src-tauri/src/clickup/poller.rs:934`) call `crate::notify::send` directly, with no focus check and no level. User decisions (2026-12-09): notify when the agent waits for the user and when it is idle for real (`Stop` without background tasks, immediately); 1 per 5 minutes per session; a 3-level setting with "waiting" as default.

## Goals / Non-Goals

**Goals:**
- One policy function decides kind × level × limit × focus, testable without Tauri.
- Backend notifications follow the same level and focus rule.

**Non-Goals:**
- Changing the delivery mechanism (`crate::notify::send`, `notify-send` on Linux).
- Grouping several notifications into one summary notification.
- Push notifications on the phone (FRI-474).

## Decisions

### D1. Policy as a pure function in the frontend, plus a thin backend gate

`shouldNotify({ kind, sessionId, level, focused, now, lastSent })` returns a boolean and the new `lastSent` map. `notify(kind, sessionId, title, body)` reads the level from `configAtom`, awaits the focus from Tauri, then decides and records `lastSent` synchronously before invoking the command, so two events at the same moment cannot both pass. The backend gets `notify::send_tracker(app, tracker, title, body)` (`tracker` = `linear` or `clickup`), which reads `Config::load().notification_level`, skips when the main window is focused, and keeps one 5-minute window per tracker. `idle` and `info` keep separate windows per session.

- Alternative: move all decisions to the backend and make the frontend send raw events. Rejected: the frontend already owns the hook-event handling and the focus check; moving it doubles the IPC for no gain.

### D2. The limit drops, never delays

A dropped notification is not queued. A delayed "agent idle" would arrive after the user already came back, which is worse than none.

### D3. Background shells do not count as pending work

`background_tasks` lists background agents and background shells. A shell such as a dev server may never end, and it is not the agent working. Only non-shell entries (no `command` field) keep a `Stop` silent. `idle_prompt` is not used: the installed `Notification` hook matcher (`src-tauri/src/setup.rs:60`) never forwards it.

### D3b. Explicit `attention` allowlist

Only `permission_prompt` and `agent_needs_input` are `attention`. Any other `Notification` type is `info`, so a future matcher change cannot leak informational notices into the default level.

### D3c. Level saved at once through a dedicated command

`set_notification_level(level)` writes only that key to the config file and the frontend updates `configAtom`. The Settings Save flow is not involved, so the backend (which reads the file) and the frontend never disagree.

### D3d. Focus trace

The `send_notification` command and `send_tracker` log each sent notification with its title and the backend's `is_focused()` reading. The walk uses that log to tell a focus bug apart from GNOME keeping old notifications in its tray.

### D4. Default `waiting`

Existing users get the quieter behavior at once. The setting brings back "All".

```mermaid
flowchart LR
  E[hook event] --> K[kind]
  K --> L{level allows kind?}
  L -- no --> X[drop]
  L -- yes --> F{window focused?}
  F -- yes --> X
  F -- no --> R{kind is input/attention/plan?}
  R -- yes --> S[send]
  R -- no --> W{last idle/info for session < 5 min?}
  W -- yes --> X
  W -- no --> S
```

## Risks / Trade-offs

- [A real idle is dropped because an informational notification of the same session used the window] → With the default level no informational kind fires, so only `idle` uses the window.
- [`isFocused()` is wrong under WebKitGTK] → The user reported notifications while focused. The walk checks it; if the frontend check is unreliable, the backend `is_focused` becomes the single source.
- [The setting is lost on save] → `notification_level` is a normal frontend-saved key, not backend-owned, so `save_config` keeps it.

## Revision 1: walk feedback (2026-12-09)

- The notification level moves from the Interface group to its own "Notifications" section of the Settings navigation, at the user's request: it is not an appearance setting.
