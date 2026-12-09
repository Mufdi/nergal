## Verified codebase facts (do not re-assume)

- `src/lib/notifications.ts:4-13`: `notify(title, body)` checks `getCurrentWindow().isFocused()` and invokes `send_notification`.
- Call sites in `src/stores/hooks.ts`: Stop `:201` (title from `stopNotificationTitle`), task completed `:206`, plan ready `:369`, question `:379`, permission denied `:442` (only when `userWasAsked`), attention `:460` (`payload.notification_type`), background agent `:473`.
- The `stop` case reads `event.background_tasks` at `src/stores/hooks.ts:174`; the backend parses it (`src-tauri/src/hooks/events.rs:103`).
- `send_notification` command: `src-tauri/src/commands/config_misc.rs:64` → `crate::notify::send` (`src-tauri/src/notify.rs:17`).
- Backend direct calls: `src-tauri/src/linear/mod.rs:1717` (Linear assignment), `src-tauri/src/clickup/poller.rs:934`.
- `Config` struct: `src-tauri/src/config.rs:119`, fields use `#[serde(default)]`. Frontend config type and `configAtom`: grep `configAtom` in `src/stores/config.ts` and the `Config` type in `src/lib/types.ts`.
- Settings sections: `src/components/settings/SettingsPanel.tsx:2121-2151` (groups Environment / Interface / Integrations / About).
- `BACKEND_OWNED_CONFIG_KEYS` exists for backend-only keys (memory note `feedback_frontend_config_stale`); `notification_level` is frontend-saved, so it must NOT be added there.

## Plan (execution order)

1. `src/lib/notificationPolicy.ts` (new, pure): types `NotificationKind = "input" | "attention" | "plan" | "idle" | "info"`, `NotificationLevel = "all" | "waiting" | "none"`, `LIMIT_MS = 300_000`, `shouldNotify(...)`.
2. `src/lib/notifications.ts`: `notify(kind, sessionId | null, title, body)` uses the policy; module-level `lastSent` map.
3. `src/stores/hooks.ts`: pass kinds through a pure mapper `notificationKindFor(...)` (new, in `src/lib/notificationPolicy.ts`). `stop` → `idle` only when no `background_tasks` entry lacks a `command` field. Attention (`:460`): `permission_prompt` / `agent_needs_input` → `attention`, anything else → `info`. Task, background agent, permission denied → `info`. Plan → `plan`. Question → `input`. Prune `lastSent` for a session on `session_end`.
4. `src-tauri/src/config.rs`: `NotificationLevel` serde enum (`all`, `waiting`, `none`) with a custom `Deserialize` that reads a `serde_json::Value`, so null, numbers, bools and unknown strings all read as `waiting`. Field `#[serde(default)] pub notification_level`, set in `impl Default for Config`; `Config` carries a container-level `#[serde(default)]`. `config_path` becomes `pub(crate)`. TS type gets `notification_level?: "all" | "waiting" | "none"`.
5. `src-tauri/src/notify.rs`: pure `tracker_should_send(level, focused, last_sent, now) -> bool`; `pub fn send_tracker(app, tracker, title, body)` reads the level with `Config::load_read_only()` (no side effects on a hot path), checks `get_webview_window("main").is_focused()` (error → unfocused), keeps a per-tracker window in a `Mutex<HashMap>`, logs each send. Linear (`linear/mod.rs:1717`) and ClickUp (`clickup/poller.rs:934`) call it. The `send_notification` command logs title + focus reading and skips the send when the pure `desktop_send_allowed(backend_focused)` is false (only `Some(true)`).
6. `src-tauri/src/commands/config_misc.rs`: pure `notification_level_patch(raw: Option<&str>, level)` patches the raw config file text (missing file → default config JSON; invalid JSON → error, never a reset; unknown keys preserved; unknown level → error). `set_notification_level(level)` reads the raw file, patches it and writes it with `atomic_write::write_atomic`; it never round-trips through `Config`. Settings: a "Notifications" select (Interface group) calls it on change, updates `configAtom`, ignores changes while a save is in flight and shows an error toast on failure. Its helper text says Linear and ClickUp assignment notices appear only with "All".

## Edge cases

- Unknown `notification_level` value in the config → treated as `waiting`.
- `background_tasks` missing from older CC payloads → idle.
- `focused` lookup fails → treat as unfocused (current behavior).
