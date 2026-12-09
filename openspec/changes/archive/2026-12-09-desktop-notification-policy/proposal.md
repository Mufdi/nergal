Linear: FRI-672

## Why

Nergal sends a desktop notification for every agent turn, task, background agent and permission denial. An active session notifies many times per hour, so the notifications that need the user get lost. The user also reports notifications piling up while Nergal has the focus.

## What Changes

- Notifications are grouped in two kinds. **Waiting** means the agent needs the user: input, attention or permission prompt, plan ready, and the agent going idle for real. **Informational** covers task completed, background agent finished, permission denied, and Linear or ClickUp assignments.
- A turn end notifies only when the agent is idle for real: a `Stop` whose `background_tasks` list is empty. A `Stop` with background work still running notifies nothing. Claude Code's `idle_prompt` notice counts as the same idle event.
- A session sends at most one idle or informational notification every 5 minutes. Input, attention, permission and plan notifications always pass.
- A new setting picks the level: **All**, **Only when the agent waits for you** (default) or **None**.
- Backend notifications (Linear, ClickUp) follow the level and skip when the Nergal window has the focus, like the frontend ones already do.

## Capabilities

### New Capabilities

- `desktop-notification-policy`: which events notify, the level setting, the per-session limit and the focus rule.

### Modified Capabilities

None. `platform-desktop-integration` keeps owning the delivery mechanism (the shared helper); this change only decides when to call it.

## Impact

- `src/lib/notifications.ts`: the policy (kind, level, per-session limit, focus check).
- `src/stores/hooks.ts`: every `notify(...)` call passes its kind and session; the `stop` case checks `background_tasks`.
- `src-tauri/src/config.rs`: new `notification_level` field (default `waiting`), saved by the frontend.
- `src-tauri/src/linear/mod.rs`, `src-tauri/src/clickup/poller.rs`: skip unless the level is `all` and the window is unfocused.
- `src/components/settings/SettingsPanel.tsx`: the level selector.
