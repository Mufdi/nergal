Linear: FRI-682

## Why

Programs ask a terminal for attention in four ways: OSC 9 and OSC 777;notify notifications, OSC 99 (kitty) notifications, the BEL byte, and OSC 9;4 progress. Nergal installs no `AlertHandler` on its wezterm-term `Terminal`, so wezterm-term drops the first three. Progress reaches the parser as an unknown OSC and is dropped too. A long build in a shell pane finishes silently, and a CLI that reports 40% never shows it.

## What Changes

- Install an alert handler for BEL and read every toast (OSC 9, OSC 777;notify, OSC 99) from the parsed actions. Toasts from auxiliary and free shells become desktop notifications through the existing pipeline; toasts from a Claude Code agent terminal are dropped, because its hooks already notify for the same events; Codex terminal toasts are kept, because Codex has no such hook.
- Fix a pre-existing bug in `notify.rs`: `notify-send` received title and body without `--`, so text starting with `-` was parsed as an option. Program text from any process in the PTY would have widened the exposure.
- Filter ConEmu OSC 9 commands (`9;9;<cwd>`, `9;12` and others) so prompt integrations do not notify.
- Add a new notification kind `program` to `desktop-notification-policy`. It notifies at levels `all` and `waiting`, never at `none`, never while the Nergal window has the focus.
- Rate-limit alerts at the source: toasts one per terminal every 2 seconds with a trailing edge, so the newest message is not lost; progress one per 100 ms, where the newest event replaces the held one whatever its type. A pump thread per terminal delivers held alerts.
- Parse OSC 99 (kitty notifications) in Nergal for the basic form: plain-text title and body, no buttons, icons or multi-chunk payloads. Termwiz does not parse OSC 99; it reaches Nergal as an unspecified OSC.
- Treat BEL as an attention signal, not a sound. A bell in a session that is not the active one makes its sidebar row glow for 10 seconds.
- Parse OSC 9;4 progress (ConEmu and Windows Terminal semantics). Termwiz hands it over as an unspecified OSC, so it never becomes a notification. Keep per-session progress state and draw a thin bar on the sidebar row, the pane header, and the tab chip of an auxiliary shell in the quake strip. Clear it on `st=0`, after 15 seconds without an update, or when the PTY exits.
- Known limit: Claude Code may only emit OSC 9;4 for terminals it recognises. Nergal does not fake `TERM_PROGRAM`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: ADDED requirements for the alert handler, OSC 99, BEL and OSC 9;4 progress parsing.
- `desktop-notification-policy`: MODIFIED "Notification kinds and level" (new `program` kind); ADDED "Terminal program notifications are limited per terminal" (also the `notify-send` `--` rule).
- `session-state-indicators`: ADDED requirements for the bell glow and the progress bar.

## Impact

- Rust: `src-tauri/src/terminal/session.rs` (alert relay, observer over parsed actions), a new `src-tauri/src/terminal/alerts.rs`, `src-tauri/src/pty.rs` (`spawn_pty` identity, pump thread, EOF close), `src-tauri/src/notify.rs` (argv fix).
- Frontend: `src/stores/hooks.ts` (two new listeners), new stores `terminalAlerts.ts` and `terminalProgress.ts`, `src/stores/sessionScope.ts` (closed-session set), `src/lib/notificationPolicy.ts` (new kind), `src/lib/shellPane.ts` (`auxTermKey`), `SessionRow.tsx`, `TerminalPane.tsx`, `src/components/quake/QuakeTerminal.tsx`, new `TerminalProgressBar.tsx`, `src/styles/globals.css`.
- No new dependency, no schema change, no new setting. The notification level setting already covers the new kind.
