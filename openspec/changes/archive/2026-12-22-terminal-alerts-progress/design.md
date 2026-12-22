# Design: terminal-alerts-progress

Linear: FRI-682. Tier M, ceremony standard.

## Context

`Terminal::new` in `src-tauri/src/terminal/session.rs` builds the wezterm-term terminal and never calls `set_notification_handler`. wezterm-term reaches the handler at `term/src/terminalstate/performer.rs` for BEL (`ControlCode::Bell`), `OperatingSystemCommand::SystemNotification` (OSC 9) and `RxvtExtension` (OSC 777;notify). With no handler these are dropped (`log::info!` only).

Nergal already runs its own termwiz `Parser` in `TerminalSession::advance_bytes` and hands the parsed `Action` list to `terminal.perform_actions`. It already inspects those actions before performing them (`sixel_modes.observe`, `kitty_gate`). That is the hook for sequences termwiz does not turn into an alert.

## Verified parser behavior (termwiz tag 20240203-110809-5046fc22, `termwiz/src/escape/osc.rs`)

| Input | Parsed as | Consequence |
|---|---|---|
| `OSC 9 ; text` (no `;` in text) | `SystemNotification(text)` | Reaches the alert handler as `ToastNotification{title:None, body:text}`. |
| `OSC 9 ; a ; b` | `Unspecified(["9","a","b"])` | `single_string!` needs exactly two params, so a text with `;` falls to `Unspecified`. wezterm-term drops it. Nergal rejoins it unless `a` is a ConEmu command number (1 to 12). |
| `OSC 9 ; 5` (ConEmu command, one param) | `SystemNotification("5")` | wezterm-term would toast `5`. Nergal drops a toast whose text is a number from 1 to 12. |
| `OSC 9 ; 4 ; st ; pr` | `Unspecified(["9","4","st","pr"])` | Never a notification. Nergal parses progress from it. `OSC 9;4;st` is also `Unspecified`. Only `OSC 9;4` with no further field becomes `SystemNotification("4")`; it is not a valid progress form and is dropped. |
| `OSC 777 ; notify ; t ; b ; c` | `RxvtExtension(["notify","t","b","c"])` | wezterm-term uses only `t` and `b` and drops `c`. Nergal reads the action itself and joins `b;c`. |
| `OSC 99 ; meta ; payload` | `Unspecified(["99", meta, payload...])` | Code 99 is not in the OSC table. Nergal parses it. |
| BEL as OSC terminator | consumed by the parser | Never `ControlCode::Bell`. |

## Decisions

### D1. The handler takes BEL; an action observer takes every toast

wezterm-term gets an alert handler that handles `Alert::Bell` only and ignores `ToastNotification`. A function `observe(&Action)` reads the parsed actions in `TerminalSession::advance_bytes` and handles every toast form itself: `SystemNotification` (OSC 9), `Unspecified(["9", ...])` (OSC 9 with `;`, ConEmu commands, progress), `RxvtExtension(["notify", ...])` (OSC 777) and `Unspecified(["99", ...])` (OSC 99). One source for toasts means no double alert and one place for the ConEmu filter and the `;` joins. It runs once per parsed action before either perform path (`perform_with_sixel_rows` or `apply_items`), so the kitty gate and sixel branches cannot skip it.

ConEmu filter: OSC 9 text that is a number from 1 to 12, and `OSC 9;n;...` for `n` in 1 to 12 except 4, are ConEmu commands (cwd report `9;9;<cwd>`, prompt marks, wait-for-key). They are dropped. Prompt integrations (oh-my-posh, Clink, `PROMPT_COMMAND`) emit them on every prompt, so without the filter they would notify every 2 seconds.

Alternatives considered:
- Byte scanner like the OSC 7501 scanner. Rejected: the scanner exists because OSC 7501 needs a reply before the chunk is parsed. The parser already splits and decodes these, including sequences that straddle reads.
- Use `Alert::ToastNotification` for OSC 9 and 777 and `observe` only for the rest. Rejected after review: it splits one feature across two paths, loses `;` in OSC 777 bodies and needs a dedupe rule.
- Patch wezterm-term. Rejected: pinned git tag, no fork.

### D2. Identity: terminal key, owner and agent flag

`spawn_aux_shell` passes `spawn_pty` the terminal key `aux_term_id(session_id, shell_id)`, `"<session>::<shell>"` (`pty.rs:2186`, `:2282`), and `spawn_pty` names it `session_id` in the reader thread. A free shell pane uses `"free::<shell>"`. The alert payload therefore carries `term_key` (the raw value), `session_id` (the owner: the part before `::`, or `null` when that part is `free`) and `pty_id`. A pure `owner_of(term_key) -> Option<&str>` does the split and is tested. The frontend title lookup, bell glow and prune all use the owner; progress is stored under the owner and the term key (D6).

After `build_terminal_session`, `spawn_pty` calls `session.set_alert_identity(term_key, owner, pty_id)` so the relay can label alerts. The relay never drops toasts for agents; D3 does that in the pump.

### D3. Drop toasts from a Claude Code agent terminal only (reversible default)

Claude Code with `preferredNotifChannel` set to iterm2, kitty or ghostty emits OSC 9, 99 or 777 for the same events Nergal already notifies through hooks (`input`, `attention`, `idle`). Its hooks are installed (`Notification` row in `setup.rs:59-60`, plus stop, plan and question hooks), so a toast would notify twice. Codex is different: Nergal installs no `Notification` and no permission hook for Codex (`desktop-notification-policy`; the archived `codex-hooks-install` change drops `PermissionRequest`), and with `tui.notifications` Codex emits OSC 9 for `approval-requested`. That toast is the only signal that Codex waits for approval, so it is kept.

Rule: toasts from the main terminal of a session whose agent resolves to Claude Code are dropped; every other toast is kept (Codex main terminal, aux shells, free shells). BEL and progress apply everywhere. The decision is made in the pump thread when it emits a `Notify`, by a pure `drops_agent_toast(term_key, owner, agent_id) -> bool` (`term_key == owner` and `agent_id == claude_code`), using `AgentRuntimeState::resolve(owner)` as `terminal_input` does (`pty.rs`, `agents.resolve(&session_id)`), because the agent registration may land after the PTY spawns. To reverse, make `drops_agent_toast` return `false`.

### D4. Policy lives in the existing frontend pipeline; flood control lives at the source

The backend emits Tauri event `terminal:alert` `{term_key, session_id, pty_id, kind: "notify"|"bell", title, body}`. A listener in `src/stores/hooks.ts` calls the existing `notify("program", owner ?? term_key, title ?? ownerName ?? "Terminal", body || title)` in `src/lib/notifications.ts`. That function reads `notification_level` and the window focus and calls `send_notification`, which re-checks the focus in the backend. No second policy implementation. `notificationPolicy.ts` gets the kind `program`, not rate limited, so the 5-minute windows stay untouched.

Level choice: `program` counts as a `waiting` kind. A program that asks for a notification explicitly asks for the user, and the default level `waiting` would otherwise drop it silently. This is a reversible default.

Alternatives: a backend `send_program` like `send_tracker` (duplicates policy; the title needs the frontend session-name atom); limit only in `shouldNotify` (the flood would cross IPC).

### D5. Flood limits: raw queue, limits at drain time, trailing edge, a pump thread

`observe` returns at once for any action that is not `Action::OperatingSystemCommand`, before it takes the relay lock: the parser emits one `Print` action per character, thousands per chunk. The handler and `observe` only push raw alerts into the relay queue, stamped with the relay clock (`Arc<dyn Fn() -> Instant + Send + Sync>`; tests pass a fake clock). Limits are applied in `drain(now)`: toasts 2 s (first passes, later ones replace one held alert that passes when the window ends), bells 1 s (leading edge), progress 100 ms for every event type: the first outside the window passes at once and any later event, a state change or a removal included, replaces the held one, which passes when the window ends. Because the removal replaces the held event, nothing passes after it, so a build that ends with `9;4;1;99` then `9;4;0` does not bring the bar back, and an alternation `9;4;3` / `9;4;0` repeated 1000 times in 50 ms yields at most 2 alerts, the last one the removal. The raw queue coalesces progress events too: a new one replaces any not-yet-drained progress event, so the queue cannot grow under a flood (the raw toast and bell entries are capped at 64, dropping the oldest). `close()` only sets `closed` and wakes the pump. The final drain with `closed` set ignores the toast window: it releases every held toast and every raw toast not yet drained, in order, then queues the progress removal if a state exists, and discards a held progress update. So `notify; notify; EOF` before the pump wakes delivers both toasts.

`terminal:alert` and `terminal:progress` use `app.emit`, not the per-terminal `Channel` of the grid updates, because the `Channel` exists only for a terminal with an attached view, and alerts must reach the frontend for background sessions and closed quake shells. `docs/architecture.md:68` records that unbounded broadcast emits froze the webview; these are bounded at the source: per terminal at most 10 progress events a second, one toast per 2 s and one bell per second, and the number of terminals is the number of open PTYs.

The reader thread blocks in `read`, so it cannot flush a held alert. A small pump thread per terminal, spawned in `spawn_pty` with the app handle, loops on a `Condvar` with timeout: it wakes when the queue is non-empty or at the deadline, drains, and emits. The reader thread sets `closed` at EOF and the pump exits after its last drain. The reader thread no longer emits alerts itself. Order across `observe` and the handler inside one chunk is not guaranteed; limits are time windows and one chunk is one instant, so it does not matter.

Alternatives: flush from the `spawn_emitter` task (`emitter.rs:60`; it has no app handle and sleeps for grid frames); leading-edge only (loses `Build finished` after `Step 1 done`).

### D6. Progress

`observe` keeps `progress: Option<{state, value, last_report}>` per terminal. A sequence that equals the current state is reported again only when 5 seconds have passed since the last report (heartbeat; the frontend clears 15 s after the last alert, so a program that sits at 99 percent stays visible). `st=0` with no state emits nothing, because some prompts send `9;4;0` on every prompt. At EOF the relay queues a removal if a state exists, outside the `agent_session` branch of the reader thread.

Frontend: `terminalProgressAtom = sessionScopedMapAtom<Record<termKey, Entry>>`, keyed by owner (`free` for free shells); each entry keeps its `pty_id`. A removal applies only to its own `term_key` and only when its `pty_id` matches the stored one, so the late EOF removal of a replaced agent pty cannot clear the new one. Liveness is explicit. A pure `applyTerminalProgress(prev, payload, now, ownerLive)` and `applyBell(prev, owner, activeId, now, ownerLive)` take it as a parameter: an update or a bell creates the bucket or entry only when `ownerLive` is true (so the first `9;4;1;40` of a live session appears), and a removal never creates anything. The source of `ownerLive` is a module-level `closedSessions: Set<string>` in `sessionScope.ts`: `pruneSessionStateAction` adds the id on every call, including for a session with no bucket, because it runs at every permanent close (`finalizeSessionCloseAction`, `sessionTabs.ts:216-237`, and the two grace-delete sites in `pendingDeletes.ts`). `sessionNameMapAtom` cannot be the source: it derives from `workspacesAtom`, which still lists a session closed by its tab. A session leaves the set through `reopenSessionState(id)`, called where the frontend creates the terminal entry for a session (re-anchor in `terminalService.ts` by the entry creation function), so a resumed session accepts alerts. The listener passes `!closedSessions.has(owner)`; the free-shell bucket `free` is always live. Rows read progress through a derived atom per owner (`selectAtom` over `terminalProgressAtom` with a shallow-equal check, created once per row), so a build that updates 10 times a second re-renders one row, not all of them. Timers live in a module `Map` keyed by `term_key`; `onPrune(value)` receives the inner record, so it clears the timer of each `term_key` in it. The bell glow has the same shape: `terminalAlerts.ts` keeps a module `Map<ownerId, timeout>`; each bell restarts the 10 s timer and stores the expiry, the timer deletes the entry, and activation, `onPrune` and a new bell cancel or replace it (the existing glow works the same way through `startBlink` in `crossSession.ts`; a `useMemo` over `Date.now()` alone would never re-render). The 15 s expiry is the pure helper `progressExpired(updatedAt, now)`.

### D7. Progress UI

A 2 px bar from one component `TerminalProgressBar`, from `docs/design.md` §1.1 and §1.2: normal `bg-primary`, error `bg-destructive`, paused `bg-yellow-500` (the StatusBar context bar already uses yellow from 70 percent, `docs/design.md` §3.10), indeterminate `.nergal-progress-indeterminate` (CSS keyframes animate in WebKitGTK; double-rAF transitions do not), static half-width bar under reduced motion.

Surfaces:
- Sidebar row (`SessionRow`, `relative isolate`): bottom edge, showing the agent terminal's progress, else the most recently updated aux shell's. Free shells have no row.
- Agent pane and free shell pane header (`TerminalPane.tsx`): the bar for the pane's own terminal key only (`pane.sessionId`, or `freeShellKey(pane.shellId)`). When the frame is drawn (`paneFrameDrawn`), the strip sits at `top-0` of the pane's outer `relative` wrapper over the 2 px top border of the frame, so it covers no content. When the frame is not drawn (single pane or fullscreen) there is no border and no padding; the strip sits at the bottom edge of the wrapper and covers 2 px of the last canvas row. The frame itself is not `relative` (`paneFrameClass.ts`); do not anchor to it.
- Auxiliary shells (quake and environment shells) are not drawn in `TerminalPane`; `src/components/quake/QuakeTerminal.tsx` draws them through `terminalService.showShell` with a tab strip (`h-7`, one `<span>` per shell, `sh.shellId`). The bar goes on the bottom edge of that shell's tab chip: the chip gets `relative`, the strip is `absolute inset-x-0 bottom-0`. The key is `auxTermKey(ownerSessionId, sh.shellId)` (`"<session>::<shell>"`, the same format as `aux_term_id` in `pty.rs`), with the owner being the session the quake overlay belongs to.

### D8. OSC 99: basic form

Termwiz does not parse OSC 99. `observe` reads `Unspecified(["99", meta, payload...])`, joins the payload params with `;` and splits `meta` on `:` into `key=value`.

Supported: `p` absent or `title` (title), `p=body` (body), `e=1` (base64 UTF-8 payload; an invalid one is ignored), `i` plus `d=0` chaining (one held chunk, 2 s TTL). Tolerated and ignored: every other key, including `a` (`focus`, `-focus`, `report`), `o` (Nergal notifies only while unfocused anyway), `u`, `f`, `t`, `w`, `n`, `s`, `c`. Ignored sequences: `p` other than title or body (`?`, `close`, `buttons`, `icon`). Nergal never replies to OSC 99, so a query goes unanswered and programs conclude the rest is unsupported. The claim that `kitten notify` uses the two-sequence form was not verified; with `e=1` support both plain and base64 encodings work.

### D9. Claude Code emission is a known limit

Empirical probe, Claude Code 2.1.341 in a PTY, `TERM=xterm-256color`, no `TERM_PROGRAM`, two runs (default, and `TERM_PROGRAM=ghostty` for the probe only): in a 22-second window with a one-line prompt typed, no OSC 9, 9;4, 99 or 777 sequence appeared. The binary has the key `terminalProgressBarEnabled` and detects terminals by environment variables and names, so progress is probably gated by terminal detection; that could not be confirmed. Nergal does not set `TERM_PROGRAM` (user decision). The progress bar may therefore never appear for Claude Code; shells and tools that emit OSC 9;4 unconditionally (for example `cargo` with `term.progress.term-integration`) work. The builder re-checks with a real session and records it in `handoff/evidence.md`. By D3, Claude Code OSC toasts would be dropped anyway.

### D10. `notify-send` argument injection (pre-existing, fixed here)

`notify::send` (`src-tauri/src/notify.rs:25-45`) passes title and body to `notify-send` as positional arguments with no `--`. GOption parses options until `--`, so text such as `--urgency=critical`, `--icon=<path>` or `-t 0` becomes an option. Before this change the text came from Nergal or the agent; with program notifications any program in the PTY controls it, including `cat` of a hostile file or an ssh session. Fix: a pure `notify_send_args(title, body) -> Vec<OsString>` that puts `--` before the two positional arguments, used by `send`, with a Red test. It protects every caller, hook notifications included.

## Flow

```mermaid
flowchart TD
    PTY[PTY bytes] --> ADV[advance_bytes]
    ADV --> PARSE[termwiz Parser: Action list]
    PARSE --> OBS[observe: OSC 9, 9;4, 777 notify, 99]
    PARSE --> PERF[terminal.perform_actions]
    PERF -->|BEL| H[bell handler]
    OBS --> Q[raw queue with clock stamps]
    H --> Q
    Q --> PUMP[pump thread: Condvar wait to next deadline]
    PUMP -->|drain: toast 2 s trailing, bell 1 s, progress 100 ms, heartbeat 5 s| EMIT[emit]
    EMIT -->|terminal:alert| FE1[hooks.ts listener]
    EMIT -->|terminal:progress| FE2[hooks.ts listener]
    FE1 -->|notify, owner title| POL[notifications.ts shouldNotify: level and focus]
    POL --> SEND[send_notification: focus check, notify-send -- title body]
    FE1 -->|bell, owner not active| GLOW[terminalBellAtom: row glow 10 s]
    FE2 --> PROG[terminalProgressAtom by owner and term key + 15 s timer]
    PROG --> BAR[TerminalProgressBar on row and own pane header]
    EOF[PTY EOF: closed flag] --> PUMP
```

## Risks

- `notify-send` passes the body to servers that may render markup: KDE Plasma and dunst accept `<a href>` and `<img>` in the body. The body is therefore escaped (`&`, `<`, `>`) in `notify.rs` for every caller (Red test). `notify.rs` does no control-character cleanup or cut: `sanitize` lives in `alerts.rs` and applies only to program toasts. Trade-off accepted: on servers without `body-markup` (dunst with `markup = no`, mako without markup) the escape shows a literal `&amp;` in hook and tracker notifications as well.
- Pump thread per terminal: one extra idle thread per PTY. It sleeps on a `Condvar` and exits at EOF.
- The pump emits after dropping the relay lock; the handler runs under the session mutex and only takes the relay lock briefly.
- A program that rings BEL on every error glows a background row at most once per second.
- The bell and the notification use `activeSessionIdAtom`; the focus of one pane in a split is not modelled.
- Codex also emits OSC 9 for `agent-turn-complete`, and Nergal already notifies the same turn end as `idle` from the Stop hook. With the window unfocused every Codex turn end can therefore show two notifications: one `idle`, one `program` (the `program` kind has no 5-minute window). This is accepted for now; the user can turn it off with `tui.notifications = false` in the Codex config, and task 8.9 records how it looks. Reversing it would need a Codex-specific drop, which the toast text does not allow reliably.
- Dropping Claude Code terminal toasts hides a toast the user might want if the hook path is off; reversible by D3. For Codex the toast is kept, so every Codex approval request now notifies when the window is unfocused, which is new behavior and the reason D3 changed.

## Out of scope

OSC 99 replies, buttons, icons and close; click-to-focus; a sound for BEL; a setting to turn program notifications off apart from the existing level; OSC 133 command-finished notifications.
