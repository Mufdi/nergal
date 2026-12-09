## 1. Policy

- [x] 1.1 Test (Red): `src/lib/notificationPolicy.test.ts` covers the scenarios "Default level drops informational notifications", "Default level keeps a question", "Level none silences everything", "Second idle within 5 minutes is dropped", "A question passes the limit", "An info notification does not block the idle one", "Sessions do not share the window", plus "focused window never notifies", "focus read failure counts as unfocused", "unknown level acts as waiting" and "two simultaneous idle events send one".
- [x] 1.2 Implement `src/lib/notificationPolicy.ts` (pure `shouldNotify`).
- [x] 1.3 `src/lib/notifications.ts`: `notify(kind, sessionId, title, body)` uses the policy and the config level.

## 2. Hook events

- [x] 2.1 Test (Red): vitest for the pure mapper `notificationKindFor(...)`: "Stop with background work stays silent", "Stop with only a background shell notifies", "Stop without background work notifies", a Codex `Stop` without `background_tasks` → `idle`, `permission_prompt` and `agent_needs_input` → `attention`, `auth_success` → `info`, permission denied → `info`.
- [x] 2.2 Update every `notify(...)` call in `src/stores/hooks.ts` with its kind and session.

## 3. Config, backend gate and setting

- [x] 3.1 Test (Red): Rust tests: `notification_level` defaults to `waiting` when absent and reads `waiting` for an unknown value; `Config::default()` has `waiting`; `tracker_should_send` drops at `waiting`, drops when focused, passes at `all` unfocused, enforces the 5-minute window per tracker (scenario "Linear assignment while focused"); `set_notification_level` writes only that key (other keys unchanged).
- [x] 3.2 Add `notification_level` to `Config` and the TS type.
- [x] 3.3 Add `notify::send_tracker` with the pure decision helper and the per-tracker window; Linear and ClickUp pollers call it; `send_notification` and `send_tracker` log title + focus reading.
- [x] 3.4 Add `set_notification_level`; Settings "Notifications" select with "All", "Only when an agent waits for you", "None" that saves on change (scenario "Change the level"); English UI copy.

## 4. Walk revision (2026-12-09)

- [x] 4.1 Test (Red): vitest: the Settings navigation lists a "Notifications" section and the notification level control renders in it, not in Interface (scenario "Change the level").
- [x] 4.2 Move the control to its own "Notifications" section of the Settings navigation.

## 5. Verification

- [x] 5.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`
- [x] 5.2 `npx tsc --noEmit && pnpm test`
- [x] 5.3 The /work gates script: `work-gates.sh main desktop-notification-policy`
- [x] 5.4 Manual (walk): with Nergal unfocused, a long agent run with subagents sends one notification at the end, not one per intermediate stop.
- [x] 5.5 Manual (walk): with Nergal focused, no desktop notification appears for any event; the log shows no "notification sent" line with a focused reading.
- [x] 5.6 Manual (walk): Settings → Notifications → "None" silences a plan-ready notification.
