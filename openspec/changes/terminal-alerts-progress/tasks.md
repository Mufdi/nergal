## 1. notify-send argument fix

- [x] 1.1 Test (Red): in `src-tauri/src/notify_args_tests.rs` assert `notify_send_args("--urgency=critical", "-t 0")` contains `--` immediately before `--urgency=critical`, with title and body last and in order, and that a normal title and body produce the same options as before plus `--`; `escape_notify_body("a & <b>x</b>") == "a &amp; &lt;b&gt;x&lt;/b&gt;"` and `notify_send_args` applies it to the body only.
- [x] 1.2 Add `notify_send_args` and `escape_notify_body` to `src-tauri/src/notify.rs` and use it in `send`; declare the test module.

## 2. Backend: alert relay (`src-tauri/src/terminal/alerts.rs`)

- [x] 2.1 Test (Red): in `src-tauri/src/terminal/alerts_tests.rs`, with a controllable fake clock and `drain(now)`, assert the scenarios of "Terminal alerts reach Nergal", "Alerts are limited with a trailing edge", "OSC 99 basic notifications", "BEL raises a bell signal" (handler part) and "OSC 9;4 progress parsing": OSC 9 body, OSC 9 with `;`, ConEmu commands `9;9;/srv/app`, `9;12`, `9;5`, `9;1;100` dropped, OSC 777 with and without title and with `;` in the body, sanitizing (`ok`, TAB, `done`, DEL gives `okdone`), cuts at 80 and 400, `free::x9` owner `null`, `owner_of` for `S1`, `S1::x1` and `free::x9`, two raw toasts with no `drain` between them followed by `close()` and a final drain pass both in order then the removal, `notify; notify` then EOF before the pump wakes delivers both, 1000 alternations of `9;4;3` and `9;4;0` within 50 ms give at most 2 alerts and the last is the removal, a removal at t=20 ms replaces the held 100 and passes at t=100 ms, a toast at 0.0 s and another at 2.1 s both pass (window reopens), toast trailing edge (t=0 and t=1.0 s pass `Step 1 done` at 0 and `Build finished` at 2.0 s; 20 toasts in 1 s pass two), bell debounce (50 in 200 ms give 1), OSC 99 title only, two-chunk `i=7`, `e=1` base64, invalid base64 ignored, unknown keys tolerated, payload with `;`, `p=?`, `p=buttons` ignored, stale chunk after 3 s, progress `st` 0 to 4, clamp, missing `pr` keeps the value, invalid `st` and `pr`, 100 updates in 50 ms give at most 2 alerts ending at 100 within 150 ms (via the returned deadline), heartbeat (silent at 2 s, one alert at 6 s), `st=0` with no state silent, held progress `99` then `0` within 100 ms passes only 99 and the removal, held `60` then error passes error last, two relays do not share the toast window (`Terminals do not share the window`), `close()` after two toasts within 100 ms flushes the first at once and the held second before the removal, a held progress update is discarded at close, `close()` queues a removal and `wait_drain` returns `None` afterwards.
- [x] 2.2 Implement `RawAlert`, `OutAlert`, `ProgressUpdate`, `ProgressState`, `AlertIdentity`, `AlertRelay` (`bell_handler`, `observe`, `drain`, `wait_drain`, `close`), `sanitize` and `owner_of` in `src-tauri/src/terminal/alerts.rs`.
- [x] 2.3 Declare `pub(crate) mod alerts;` and the test modules in `src-tauri/src/terminal/mod.rs`.

## 3. Backend: session wiring

- [x] 3.1 Test (Red): in `src-tauri/src/terminal/session_alerts_tests.rs` use one fresh `TerminalSession` per case: `ESC ] 9 ; Build finished BEL` yields one notify; `ESC ] 9 ; 4 ; 1 ; 40 BEL` yields one progress and no notify; `ESC ] 9 ; a ; b BEL` yields a notify with body `a;b`; `ESC ] 777 ; notify ; T ; b ; c BEL` yields body `b;c`; a lone `0x07` yields one bell; `ESC ] 0 ; title BEL` yields no bell; `ESC ] 9 ; 4 ; 1 ; 4` split from `0 BEL` across two `advance_bytes` calls yields 40; a writer `Vec<u8>` stays empty after `ESC ] 99 ; i=1:p=? ; ST` and after any other OSC 99 (no reply to the PTY).
- [x] 3.2 Create the relay before `Terminal::new`, install the bell handler, run `observe` in `advance_bytes`, add `alerts()` and `set_alert_identity` in `src-tauri/src/terminal/session.rs`.

## 4. Backend: events

- [x] 4.1 Test (Red): in `src-tauri/src/pty.rs` tests, `alert_payload` and `progress_payload` produce JSON with `term_key`, `session_id` (owner, `null` for a free shell), `pty_id`, `kind`, `title`, `body` and `state`, `value` (`state: null` for a removal); an aux key `S1::x1` gives owner `S1`.
- [x] 4.2 Test (Red): pure `drops_agent_toast(term_key, owner, agent_id)`: true for `S1`/`S1` with Claude Code; false for `S1`/`S1` with Codex; false for `S1::x1`/`S1` with Claude Code; false for `free::x1`/`None`; false for `S1`/`S1` with `agent_id` `None` (session not registered yet).
- [x] 4.3 Test (Red): in `src-tauri/src/pty.rs` tests, `on_reader_eof(relay, agent_session)` closes the relay for `agent_session` true and false: `wait_drain` returns `None` afterwards in both cases and a progress removal is queued when a state existed.
- [x] 4.4 In `spawn_pty` set the alert identity, spawn the pump thread that emits `terminal:alert` and `terminal:progress`, and call `on_reader_eof(&relay, agent_session)` after the reader loop, outside the `agent_session` branch, in `src-tauri/src/pty.rs`.

## 5. Frontend: policy kind and stores

- [x] 5.1 Test (Red): in `src/lib/notificationPolicy.test.ts` assert `shouldNotify` for kind `program`: sends at `waiting` and `all`, drops at `none`, drops when `focused` is true, does not write `lastSent`.
- [x] 5.2 Add `"program"` to `NotificationKind` in `src/lib/notificationPolicy.ts`.
- [x] 5.3 Test (Red): in `src/stores/terminalProgress.test.ts` assert `applyTerminalProgress` (set, update, removal, a removal from another `term_key` ignored, `free` bucket), `rowProgress` (agent terminal wins, else newest aux, none for `free`), `progressExpired` (14 999 ms false, 15 000 ms true), a removal with an older `ptyId` is ignored, an update for a live owner with no bucket creates it (the first `9;4;1;40` shows), a removal never creates a bucket, an update for an owner with `ownerLive` false creates none, a late event after `finalizeSessionCloseAction` with the session still in `workspacesAtom` creates none (store test with `terminalService` mocked), a resumed session accepts alerts again after `reopenSessionState`, the timer wiring with fake timers (heartbeat at 5 s and 10 s keeps the entry until 25 s; silence clears at 15 s), the derived per-owner atom re-renders only for its owner, and that `pruneSessionStateAction` clears the entries and cancels every timer of that session.
- [x] 5.4 Implement `src/stores/terminalProgress.ts` and the `closedSessions` set with `reopenSessionState` in `src/stores/sessionScope.ts` (hook the entry creation in `terminalService.ts`).
- [x] 5.5 Test (Red): in `src/stores/terminalAlerts.test.ts` assert `applyBell` (inactive stores `now + 10_000`, active returns the same map, free shell `null` owner ignored, second bell restarts), `clearBell`, `bellGlowActive`, the first bell of a live owner with no entry creates it, a bell for an owner with `ownerLive` false creates no entry, a late bell after `finalizeSessionCloseAction` with the session still in `workspacesAtom` creates none, and with fake timers the glow entry is deleted 10 s after the last bell, a second bell at 6 s moves the expiry to 16 s, activation cancels the timer, and prune cancels it.
- [x] 5.6 Implement `src/stores/terminalAlerts.ts` and the activation clearing.
- [x] 5.7 Test (Red): in `src/stores/terminalAlertsListener.test.ts` (model: `src/stores/programStatus.test.ts`): a notify payload for `S1::x1` without title sends `send_notification` with the name of `S1` as title at level `waiting` with the window unfocused; with a program title it sends that title; a free-shell payload sends title `Terminal`; level `none` and a focused window send nothing; a bell for an active session or a free shell sets no glow; a bell does not change attention state.
- [x] 5.8 Register the `terminal:alert` and `terminal:progress` listeners in `src/stores/hooks.ts` and add the payload types to `src/lib/types.ts`.

## 6. Frontend: UI

- [x] 6.1 Test (Red): in `src/components/terminal/terminalProgressBar.test.ts` assert `progressBarModel` for normal 40 (width 40, `ariaNow` 40, primary class), error 60 (destructive class), paused 30 (warning class), indeterminate (stripe class, no `ariaNow`); `paneTerminalKey` for an agent pane and a free shell pane, and `auxTermKey("S1", "x1") == "S1::x1"`.
- [x] 6.2 Implement `src/components/terminal/TerminalProgressBar.tsx`, `paneTerminalKey` and the reduced-motion rule in `src/styles/globals.css`.
- [x] 6.3 Render the bar on `SessionRow.tsx` (from `rowProgress`) and `TerminalPane.tsx` (own terminal key only, placement per design D7) and on the quake shell tab chip in `src/components/quake/QuakeTerminal.tsx` (key `auxTermKey`); render the bell glow on `SessionRow.tsx` through the existing `data-session-glow` span.
- [ ] 6.4 Screenshot check: sidebar row and pane header with normal, error, paused and indeterminate bars, a glowing background row, a quake-shell bar that shows on its tab chip and the row but not on the agent pane header, against the specs "Terminal progress bar" and "Bell glow on an inactive session row".
- [ ] 6.5 Screenshot check: a single pane and a fullscreen pane with a bar (no frame drawn) cover only 2 px of the last row.

## 7. Docs

- [x] 7.1 Add a "Terminal alerts" paragraph (events, pump thread, limits) to `docs/architecture.md` after the IPC discussion; the file has no event list.

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [x] 8.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.3 Manual, in a quake shell: `printf '\033]9;Build finished\007'`, `printf '\033]777;notify;Deploy;Done\007'`, `printf '\033]99;;Hello\033\\'`. With the window unfocused and level `waiting`, one desktop notification each; none while the window is focused; none at level `none`.
- [ ] 8.4 Manual: `for i in $(seq 20); do printf '\033]9;x\007'; done` shows two notifications at most; `printf '\033]9;Step 1\007'; sleep 1; printf '\033]9;Build finished\007'` shows both.
- [ ] 8.5 Manual: `printf '\033]9;9;/tmp\007'` and `printf '\033]9;12\007'` show nothing.
- [ ] 8.6 Manual: a notification whose text is `--urgency=critical` shows as plain text with normal urgency.
- [ ] 8.7 Manual: `printf '\033]9;4;1;40\007'` in a quake shell draws 40 percent on the quake shell tab chip and the row, none on the agent pane header; `;2;` red, `;4;` yellow, `;3;` stripe, `;0;` removes; a steady `99` repeated every 2 s stays past 15 s; with no update it clears after 15 s; closing the shell clears it; ending an agent terminal (exit its agent) clears its bar too.
- [ ] 8.8 Manual: with session B in the background, `sleep 3; printf '\a'` in a shell of B makes its row glow for 10 s; activating B clears it; a bell in the active session does nothing.
- [ ] 8.9 Manual: run Claude Code in a session, record in `handoff/evidence.md` whether it emits OSC 9;4 or OSC toasts (design D9) and that no duplicate notification appears. Run Codex, trigger an approval request and confirm one notification. Let a Codex turn end with the window unfocused and record whether `idle` and the OSC 9 `program` notification both show (design Risks); record it in `handoff/evidence.md`.
- [ ] 8.10 Manual: a notification body `a & <b>x</b>` shows as that literal text.
- [x] 8.11 Audit added comments (WHY only) and scan the change dir and untracked files for real machine paths.

## 9. Review fixes

- [x] 9.1 Test (Red) in `src/stores/terminalAlertsReview.test.ts`: aux shell progress `S1::x1` is absent from the pane header key `S1` and present on its own key and the row; a free shell shows on its own key and has no row; pruning a session releases its derived atoms. Implemented in `src/stores/terminalProgress.ts` (`onSessionPruned` hook).
- [x] 9.2 Test (Red) in `src-tauri/src/pty_alert_route_tests.rs`: a Claude Code main terminal still routes BEL and progress, drops its toast; other terminals keep toasts. Extracted `alert_route` and used it in `spawn_alert_pump` in `src-tauri/src/pty.rs`.
- [x] 9.3 Settings label "Agent waits or a program notifies" plus help text in `src/components/settings/SettingsPanel.tsx`; delta spec `desktop-notification-policy` MODIFIES "Notification level setting".
- [x] 9.4 Payload owner field keeps the name `session_id` (pinned by locked tests); doc notes added in `src-tauri/src/pty.rs` and `src/lib/types.ts`.
- [x] 9.5 Progress timers are cancelled through `onSessionPruned`, the same mechanism as bell timers; `sessionScopedMapAtom` no longer takes an `onPrune` for progress.
- [x] 9.6 In `src/components/terminal/TerminalPane.tsx` the bar renders before the label pill so the pill paints over it.
- [x] 9.7 Test (Red) in `src/stores/terminalAlertsReview.test.ts`: the `terminal:alert` listener in `src/stores/hooks.ts` drops a toast whose owner session is closed.

## 10. Security review fixes

- [x] 10.1 Test (Red) then fix: a program notification title always starts with the session name (`programNotificationTitle` in `src/lib/paneLabelText.ts`, used by `src/stores/hooks.ts`; `programNotificationTitle.test.ts`). Two assertions of the locked `terminalAlertsListener.test.ts` ("program title wins") changed to the prefixed title because they encoded the old rule.
- [x] 10.2 Test (Red) then fix: Rust `sanitize` drops hidden format characters (`alerts_security_tests.rs`, `src-tauri/src/terminal/alerts.rs`).
- [x] 10.3 Test (Red) then fix: held OSC 99 `d=0` chunks are cut to the 80 and 400 limits while accumulating (`alerts_security_tests.rs`, `pending_osc99_chars` test accessor).
