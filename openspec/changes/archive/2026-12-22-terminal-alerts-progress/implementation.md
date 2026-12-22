# Implementation Plan: terminal-alerts-progress

> Grounded in the codebase of branch `mufdidev/fri-678-terminal-capabilities` at commit 5c302e31, symbols verified 2026-12-09. Line numbers drift when sibling changes land first; re-anchor by symbol name.

## Builder coordination

The terminal changes of the FRI-678 batch are built one after the other on one branch. `terminal-text-attributes-cursor` is already built (commit 72b838fb): it changed `session.rs` (`grid_snapshot`), `types.rs` (`CellSnapshot`), `differ.rs`, `terminalService.ts`, `cursorBlink.ts`, `repaintRows.ts` and `textDecorations.ts`. `terminal-links` is planned and will add `wrapped` to `GridSnapshot`/`GridRow` and edit `terminalService.ts` mouse code; `terminal-clipboard-search` and `terminal-kitty-keyboard` follow. Re-read every shared file before editing and re-anchor by symbol name.

- `src-tauri/src/terminal/session.rs`: this change adds one field (`alerts: AlertRelay`), creates the relay as a local before `Terminal::new` (so `let terminal` becomes `let mut terminal`), installs the bell handler, adds an `observe` loop in `advance_bytes` and `set_alert_identity`/`alerts` accessors. `terminal-kitty-keyboard` edits `key_down`, wraps the writer and adds `kitty_flags` in the same constructor: keep the handler install and the writer wrapper as separate statements.
- `src-tauri/src/terminal/types.rs`: this change adds nothing; alert payloads live in `alerts.rs`.
- `src-tauri/src/pty.rs`: this change edits `spawn_pty` (identity call after `build_terminal_session`, pump thread spawn, EOF removal) and the reader thread. `terminal-kitty-keyboard` edits `terminal_input_for_agent`, far from these spots.
- `src-tauri/src/notify.rs`: only this change touches it.
- `src/components/quake/QuakeTerminal.tsx` and `src/lib/shellPane.ts`: this change adds the bar on the shell tab chip and the `auxTermKey` helper; no sibling edits them.
- `src/stores/sessionScope.ts`: this change adds the `closedSessions` set to `pruneSessionStateAction`; nobody else edits it.
- `src/components/terminal/TerminalPane.tsx`: this change adds the bar; `terminal-links` and `terminal-clipboard-search` edit `terminalService.ts`, not this file.
- `src/stores/hooks.ts` (listener block near `terminal:kitty-capped`), `src/lib/types.ts`: append only.
- `src/styles/globals.css`: append after `.nergal-progress-indeterminate`.
- `src-tauri/src/terminal/mod.rs`: add `pub(crate) mod alerts;` and test modules next to the existing ones.

## Verified codebase facts (do not re-assume)

- wezterm-term (tag 20240203-110809-5046fc22): `Alert` enum at `term/src/terminal.rs:37-62` (`Bell`, `ToastNotification{title: Option<String>, body: String, focus: bool}`, others); `trait AlertHandler: Send + Sync { fn alert(&mut self, alert: Alert) }` at `terminal.rs:64`; `TerminalState::set_notification_handler(Box<dyn AlertHandler>)` at `term/src/terminalstate/mod.rs:617`. Alert call sites: BEL `performer.rs:435`, OSC 9 `performer.rs:886-896`, OSC 777 notify `performer.rs:897-918`.
- termwiz `OperatingSystemCommand::parse` falls back to `Unspecified(Vec<Vec<u8>>)` on any parse error (`termwiz/src/escape/osc.rs:151-164`). `single_string!` requires `osc.len() == 2` (`osc.rs:269-276`), so `OSC 9;4;1;40` and `OSC 9;a;b` become `Unspecified`. Code `99` is not in the OSC code table, so `from_code("99")` fails and the parse is `Unspecified` too. `RxvtProprietary` collects params after the first into `RxvtExtension(Vec<String>)` (`osc.rs:318-324`).
- `TerminalSession` struct is `src-tauri/src/terminal/session.rs:138`; it owns `parser: termwiz::escape::parser::Parser` and calls `self.parser.parse_as_vec(&guarded)` inside `advance_bytes` (`session.rs:360-406`) before `perform_with_sixel_rows` (`:408`) or `apply_items` (`:458`). `sixel_modes.observe(action)` at `:415` and `:423` is the existing per-action observer.
- `Terminal::new(size, Arc::new(config), "nergal", env!("CARGO_PKG_VERSION"), writer)` is built in `with_config_and_pixels` (`session.rs:229-235`). `Terminal` derefs mutably to `TerminalState`.
- `take_kitty_capped_notice` (`session.rs:299`) is the existing "drain a flag after advance_bytes" pattern. The reader thread in `pty.rs` calls `advance_bytes` at `pty.rs:1396` under `reader_session.lock()` and emits events after releasing it (`terminal:kitty-capped`, `pty.rs:1407-1417`); the PTY EOF block follows the loop (`pty.rs:1424+`). `eof_session` and `eof_pty_id` are the ids available there.
- `build_terminal_session` is `pty.rs:172-190`; it wraps the writer in `PtyWriteQueue` and returns the `TerminalSession`. It receives no app handle and no session id, so the handler cannot emit events: it only fills the queue.
- Notifications: `src/lib/notifications.ts` `notify(kind, sessionId, title, body)` reads `notification_level` and the window focus, then calls `send_notification` (`src-tauri/src/commands/config_misc.rs:64`, which re-checks the focus in the backend). `src/lib/notificationPolicy.ts` defines `NotificationKind`, `RATE_LIMITED = {idle, info}` and `shouldNotify` (level `none` drops all; any level except `all` drops `info`). `send` in `src-tauri/src/notify.rs:25` uses `notify-send` on Linux with no action and no wait.
- Frontend listener model: `terminal:kitty-capped` in `src/stores/hooks.ts:502` takes `{session_id, pty_id}`. Session-keyed maps must be created with `sessionScopedMapAtom` (`src/stores/sessionScope.ts`) so `pruneSessionStateAction` reclaims them. `sessionNameMapAtom` is in `src/stores/workspace.ts:92`; `activeSessionIdAtom` is in the same file.
- Glow: `SessionRow.tsx` renders `<span data-session-glow ...>` when `glowColor` (from `rowGlowColor`) is set; the row root has `relative isolate`. `NEUTRAL_SESSION_COLOR` is `src/stores/sessionColors.ts:22` (`.text` and `.bubble` classes). Blink timers follow `startBlink` in `src/stores/crossSession.ts` (`BLINK_MS = 10_000`).
- Pane header: `TerminalPane.tsx` renders the legend as `<div data-pane-label ...>` at the top of an outer `relative` wrapper; the frame inside is `overflow-hidden` (`docs/design.md` §3.10 "Pane legend").
- `.nergal-progress-indeterminate` and its keyframes are in `src/styles/globals.css` (~line 1133). `src/components/ui/ProgressBar.tsx` is indeterminate-only and primary-only.
- Identity: `spawn_aux_shell` computes `term_id = aux_term_id(&session_id, &shell_id)` (`pty.rs:2186-2188`, `:2223`) and passes it to `spawn_pty` as `session_id` (`pty.rs:2282`); `spawn_pty(..., session_id: &str, agent_session: bool, ...)` is `pty.rs:1317-1330`. The reader thread's `eof_session` is therefore `"S1::x1"` for an aux shell and `"free::x1"` for a free shell pane (`src/lib/shellPane.ts:10-18`). `sessionNameMapAtom` knows only real session ids.
- `ToastNotification` for OSC 777 carries only `params[1]` and `params[2]` (`performer.rs:897-918`); a body with `;` is cut. `Action::OperatingSystemCommand(Box<OperatingSystemCommand>)` carries `SystemNotification(String)`, `RxvtExtension(Vec<String>)` and `Unspecified(Vec<Vec<u8>>)`.
- `notify::send` spawns `notify-send` with `--app-name`, `--expire-time`, `--urgency`, then `title` and `body` positionally and no `--` (`src-tauri/src/notify.rs:31-38`).
- `base64 = "0.22"` is already a dependency (`src-tauri/Cargo.toml:53`).
- `onPrune?: (value: T) => void` receives the stored value, not the key (`src/stores/sessionScope.ts:15-24`).
- The pane frame class is `rounded-lg border-2 ... px-2 pb-2 pt-4 ... overflow-hidden` only when `paneFrameDrawn`; otherwise just `overflow-hidden bg-terminal-surface`, and the frame is not `relative` (`src/components/terminal/paneFrameClass.ts:15-26`).
- Claude Code 2.1.341 probe results are in `design.md` D9.

## Plan

### Phase 1. `notify.rs` argument and body fix (independent, first)

- Add pure `escape_notify_body(body) -> String` replacing `&`, `<`, `>` with `&amp;`, `&lt;`, `&gt;` (in that order for `&`), applied inside `notify_send_args` to the body only.

- Extract `pub(crate) fn notify_send_args(title: &str, body: &str) -> Vec<std::ffi::OsString>` returning `["--app-name=nergal", "--expire-time=4000", "--urgency=normal", "--", title, body]`; `send` uses it. Gate with `#[cfg(target_os = "linux")]` like the call site, and keep the test cfg-gated.

### Phase 2. Backend: `terminal/alerts.rs` (pure, unit-testable)

- Types: `RawAlert` (`Bell`, `Notify{title, body}`, `Progress(ProgressUpdate)`, stamped with the clock time), `OutAlert` (`Bell`, `Notify`, `Progress`), `ProgressUpdate{state: Option<ProgressState>, value: Option<u8>}`, `ProgressState`, `AlertIdentity{term_key, owner: Option<String>, pty_id}`.
- `AlertRelay` = `Arc<Shared>` with `Mutex<Inner>` + `Condvar` + injected clock `Arc<dyn Fn() -> Instant + Send + Sync>`. `Inner` holds the raw queue, identity, the held toast, held progress, last bell, last toast, `progress` state with `last_report`, the pending OSC 99 chunk, and `closed`.
- Raw queue: a new progress event replaces any not-yet-drained progress event; toasts and bells are capped at 64 entries, oldest dropped. `drain` applies one 100 ms window to progress whatever the type (first passes at once, later replaces the held one). `close()` sets `closed`; the final drain with `closed` releases every held and every raw toast in order, then the removal, and discards held progress.
- `bell_handler(&self) -> Box<dyn AlertHandler>`: pushes `RawAlert::Bell` for `Alert::Bell`, ignores everything else.
- `observe(&self, action: &Action)`: `SystemNotification(text)` (drop when the text parses as 1..=12), `RxvtExtension(["notify", title, rest...])` (body = rest joined with `;`, a single field is the body), `Unspecified(params)` dispatched on `params[0]`: `"9"` (`params[1] == "4"` progress; numeric 1..=12 ignored; otherwise rejoin `params[1..]` as a toast), `"99"` (OSC 99 per D8). Return at once for any action that is not `Action::OperatingSystemCommand`, before locking.
- `sanitize(text, max_chars)`: drop `char::is_control`, then `chars().take(max)`; title 80, body 400; empty title and body drops the toast.
- `owner_of(term_key: &str) -> Option<&str>`: `split_once("::")` first part, `None` when it is `free`; a key with no `::` is its own owner.
- `drain(&self, now) -> (Vec<OutAlert>, Option<Instant>)` applies the limits of D5 and D6; `wait_drain(&self) -> Option<Vec<OutAlert>>` blocks on the `Condvar` until work or a deadline and returns `None` after `closed` and an empty final drain; `close(&self)` sets `closed`, flushes the held toast at once, discards a held progress update and queues a progress removal if a state exists. A progress state change or removal discards the held progress update.
- Edge cases: `pr` parsed as `u32` then clamped to 100; `9;4;2` and `9;4;4` without `pr` keep the stored value; `st=0` with no state emits nothing; an unchanged state emits only after 5 s.

### Phase 3. Session wiring (`session.rs`)

- Create the relay before `Terminal::new` (`session.rs:229-235`), make the binding `let mut terminal`, call `terminal.set_notification_handler(relay.bell_handler())`, store the relay in `alerts`.
- In `advance_bytes`, right after `self.parser.parse_as_vec(&guarded)`, loop `for action in &actions { self.alerts.observe(action) }`.
- `pub fn alerts(&self) -> AlertRelay` (clone of the `Arc`) for the pump, and `pub fn set_alert_identity(&mut self, identity)`.

### Phase 4. Emit (`pty.rs`)

- In `spawn_pty`, right after `build_terminal_session`: `session.set_alert_identity(AlertIdentity{ term_key: session_id, owner: owner_of(session_id), pty_id, })` and take `let relay = session.alerts()` before the session is wrapped in the handle.
- Pure `drops_agent_toast(term_key, owner, agent_id) -> bool` (true only when `term_key == owner` and the agent is Claude Code). Spawn the pump thread: `while let Some(batch) = relay.wait_drain() { for alert in batch { if Notify and drops_agent_toast(.., agents.resolve(owner)) { continue } emit } }`. Emit `terminal:alert` `{term_key, session_id, pty_id, kind, title, body}` and `terminal:progress` `{term_key, session_id, pty_id, state, value}` through free functions `alert_payload` and `progress_payload`.
- Reader thread: remove nothing from the existing flow; after the loop call a pure `on_reader_eof(relay: &AlertRelay, agent_session: bool)` that closes the relay for both values of `agent_session` (outside the `agent_session` branch at `pty.rs:1434`), so the wiring has a test.

### Phase 5. Frontend stores and listeners

- `src/stores/terminalProgress.ts`: `ProgressEntry{state, value, ptyId, updatedAt}`, `terminalProgressAtom = sessionScopedMapAtom<Record<string, ProgressEntry>>({}, clearTimersOf)`, pure `applyTerminalProgress(prev, payload, now, ownerLive)` (keyed `owner ?? "free"` then `term_key`; a removal touches only its own `term_key` and only when `ptyId` matches; an update creates a missing bucket only when `ownerLive`, a removal never creates one; see design D6), and a per-owner derived atom `rowProgressAtomFor(owner)` built with `selectAtom` and a shallow-equal check, pure `progressExpired(updatedAt, now)`, pure `rowProgress(record, ownerId)` (agent terminal first, else newest aux), and timers in a module `Map` keyed by `term_key`.
- `src/stores/sessionScope.ts`: add `closedSessions: Set<string>`, filled by `pruneSessionStateAction` on every call, plus `reopenSessionState(id)` and `isSessionClosed(id)`. Call `reopenSessionState` where `terminalService.ts` creates the entry of a session (re-anchor by symbol).
- `src/stores/terminalAlerts.ts`: `terminalBellAtom = sessionScopedMapAtom<number>(...)` with `onPrune` cancelling the owner's timer, a module `Map<ownerId, timeout>` (each bell restarts it, activation and prune cancel it, expiry deletes the entry; model: `startBlink` in `src/stores/crossSession.ts:82-94`), `applyBell(prev, owner, activeId, now, ownerLive)`, `clearBell`, `bellGlowActive`, `BELL_GLOW_MS = 10_000`.
- `src/stores/hooks.ts`: listeners for `terminal:alert` and `terminal:progress` beside `terminal:kitty-capped`. Notify: title from the program, else the owner name from `sessionNameMapAtom`, else `Terminal`. Bell: ignore when `session_id` is null or equals the active session. A subscription on `activeSessionIdAtom` clears that session's bell; check `sessionActivation.ts` for an existing hook first.
- `src/lib/notificationPolicy.ts`: add `"program"`.
- `src/lib/types.ts`: payload interfaces.

### Phase 6. UI

- `TerminalProgressBar.tsx` with pure `progressBarModel(entry)`.
- `SessionRow.tsx`: bar at the bottom edge from `rowProgress`; bell glow through the existing `data-session-glow` span with `NEUTRAL_SESSION_COLOR` when no conversation glow is set.
- `src/components/quake/QuakeTerminal.tsx`: aux shells are drawn here (`terminalService.showShell`, `region: "quake"`, tab strip at the `h-7` row, one `<span key={sh.shellId}>` per shell). Add `relative` to the chip and a `TerminalProgressBar` at its bottom edge with key `auxTermKey(ownerSessionId, sh.shellId)`; add the pure helper `auxTermKey` beside `freeShellKey` in `src/lib/shellPane.ts` (same `"<session>::<shell>"` format as `aux_term_id`).
- `TerminalPane.tsx`: bar for the pane's own terminal key (the session id for an agent pane, the shell key for a shell pane; resolve it where the pane already knows it and add a pure helper `paneTerminalKey(pane)` with a test); placement per D7.
- `globals.css`: reduced-motion rule for the stripe.

### Phase 7. Docs

- `docs/architecture.md` has no event list (it only mentions `emit()` near lines 66 and 75). Add a short "Terminal alerts" paragraph after that IPC discussion naming `terminal:alert` and `terminal:progress`, the pump thread and the trailing-edge limits.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | Existing tests assert the old argv. | Search `notify.rs` tests; update them. |
| 2 | Limits break under a fake clock that never advances. | Tests advance the clock explicitly; `wait_drain` takes the real clock in production only. |
| 2 | The handler runs under the session mutex. | It only locks the relay briefly and never emits. |
| 3 | A toast in the same chunk as a bell reorders. | Accepted (D5). |
| 4 | Pump thread leaks. | `close()` at EOF; test that `wait_drain` returns `None` after `close`. |
| 4 | `drops_agent_toast` hides a wanted toast. | Reversible (D3); Codex main terminal is never dropped. |
| 5 | Timers survive a pruned session. | `onPrune` clears the timers of every `term_key` in the stored record; test. |
| 6 | Bar covers canvas content when no frame is drawn. | 2 px strip on the last row in that case; manual check in task 6.5. |

## Manual checks (walk)

In an aux shell (quake) and a free shell pane run `printf` for OSC 9, OSC 777, OSC 99, BEL and each OSC 9;4 state. With a second session active, ring the bell from an aux shell of the first and see its row glow. Run `cargo build` with `CARGO_TERM_PROGRESS_TERM_INTEGRATION=true` in a pane. Run a prompt that sends `9;9;<cwd>` (or `printf '\033]9;9;/tmp\007'`) and confirm no notification. Record whether Claude Code emits OSC 9;4 in `handoff/evidence.md`.
