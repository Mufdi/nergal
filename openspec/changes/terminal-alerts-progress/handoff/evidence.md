## Build

Commands run in the worktree (Green phase, Red tests untouched):

- `cargo clippy --all-targets -- -D warnings` (src-tauri): `0 errors, 1 warnings` (the warning is the pre-existing `unused dependency pulldown-cmark`).
- `cargo test` (src-tauri): `cargo test: 2600 passed, 6 ignored (5 suites, 83.93s)`, including `alerts_tests`, `session_alerts_tests`, `pty_alerts_tests` and `notify_args_tests`.
- `rtk proxy cargo fmt --check` (src-tauri): exit 0. Touched files formatted with `rustfmt --edition 2024 --config skip_children=true`.
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files  203 passed (203)`, `Tests  2091 passed (2091)`.

Deviations and notes:

- `onPrune` in `sessionScopedMapAtom` only receives the stored value (pinned by `sessionScope.test.ts`), and a bell value is a bare expiry number, so the bell timer cannot be found from it. Added `onSessionPruned(hook)` in `src/stores/sessionScope.ts`; `terminalAlerts.ts` uses it to cancel the owner timer.
- `reopenSessionState(key)` is called in `terminalService.ts` right after `entries.set(key, entry)` in the terminal-entry creation path.
- `NotificationKind` already contained `program` from the test-writer stub, so 5.2 needed no change.
- Manual, walk and screenshot tasks (6.4, 6.5, 8.3 to 8.11) are not done and stay unchecked.

## Gates (orchestrator, base 0f6d8c9f)
- work-gates.sh: 5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, Red locks PASS (9). B5 security REQUIRED by path match: covered by the batch security review (notify-send argv and body escaping are real boundaries).
- Full suite: vitest 203 files / 2091 tests, cargo 2600 passed / 6 ignored, clippy clean, fmt clean, tsc clean.
- Note: its two lines in src/components/terminal/terminalService.ts (import + reopenSessionState call) landed in the FRI-681 review-fix commit, which edited the same file.

## Review fixes

- Important 1 (progress routing): new `src/stores/terminalAlertsReview.test.ts`. Pre-fix the prune-release case failed (red: 2 failed, 3 passed in the file, the routing cases already held); green after `onSessionPruned` release in `terminalProgress.ts`. 4 routing cases now guard `termProgressAtomFor`, `rowProgressAtomFor` and `paneTerminalKey`.
- Important 2 (agent terminal BEL and progress): new `src-tauri/src/pty_alert_route_tests.rs`. Red: compile error (`alert_route`, `AlertRoute` missing). Green: `cargo test --lib alert` 55 passed after extracting `alert_route` and using it in `spawn_alert_pump`.
- Important 3 (Settings copy): label now "Agent waits or a program notifies" with help text; delta spec MODIFIES "Notification level setting" (copy only, no test per rule).
- Nit 1: locked tests pin `session_id` in both payloads, so the name stays; doc notes on `alert_payload` and `TerminalAlertPayload`.
- Nit 2: progress timers now cancel through `onSessionPruned` like bells (single mechanism); existing prune-timer tests in `terminalProgress.test.ts` stay green.
- Nit 3: bar rendered before the label pill in `TerminalPane.tsx` (pill paints above at equal z-index). Visual, covered by task 6.4 screenshot check.
- Nit 4: red `drops a toast whose owner session is closed` (a notification was sent); green after the `isSessionClosed` guard in `hooks.ts`.
- Nit 5: derived atom caches released on prune (test in Important 1 file).
- Gates: `pnpm test` 209 files / 2110 tests pass, `tsc --noEmit` clean, `cargo fmt --check` clean. Clippy `-D warnings` currently fails only on `build_terminal_session_with_config` never used (kitty agent work in `pty.rs`, not this change).


## Security review fixes
- Security nit 2 (impersonation): red `always prefixes the session name`, `strips hidden and bidi characters`, `falls back to Terminal` (`programNotificationTitle.test.ts`) and `sanitize_drops_hidden_format_characters` (U+202E and others survived); green after the prefix helper and `is_hidden_format`.
- Security nit 4 (OSC 99 growth): red `unfinished_osc_99_chunks_are_capped_while_accumulating` and `control_characters_in_a_chunk_do_not_eat_the_visible_budget` (the held buffer grew to 25 000+ characters); green after `append_capped` sanitizes and cuts each chunk.
- Locked-file ruling needed: the two edited assertions in `src/stores/terminalAlertsListener.test.ts` change that file hash in `handoff/.red-tests`.

## Lock ruling (orchestrator, security review)
- Two assertions in the locked `src/stores/terminalAlertsListener.test.ts` pinned "program title wins", which the security review replaced with "session name prefixes the program title" (anti-impersonation). The spec delta changed accordingly; the edit is accepted and the file re-locked.

Close gates 2026-12-21 (HEAD 76ad82b6): batch-wide comment audit (44 WHAT comment lines removed in 25 files, comment-only; locked test files untouched, 273/273 locks match) and path scan of the diff, the change dirs and untracked files: no real machine path. Gates after it: clippy clean, cargo test 4840/0/6, fmt clean, tsc clean, pnpm test 2749 passed, openspec validate valid for all 12 changes.

## Close checks 3 (2026-12-21, installed deb e7bf916a, then the walk-fix-6 deb)
Driven with `nergal ctl`, xdotool and `dbus-monitor "interface='org.freedesktop.Notifications'"` (logs in the work folder) in the test-clui sessions "test panes 22" (Claude Code) and "test pasos" (Codex). Program output was written to the terminal device of the pane or shell (the bytes a program there prints). Nergal was closed at 20:14 for an install of the walk-fix-6 deb (deb12 of 7f8ce605; its only code change on the key and alert paths, from 11fb41b0, is the snap to the live bottom on input); the checks marked (new deb) ran on it. Screenshots in the work folder walk-shots/close3/.
- 6.4 PASS. Agent terminal of "test panes 22": normal 40 green, error 60 red, paused 30 yellow on the pane header (top border) and the sidebar row; indeterminate shows a stripe that moves between frames; the label pill paints over the bar; `9;4;0` removes both (agent-states.png, agent-indeterminate.png, agent-removed.png). Quake shell `9;4;1;40`: bar on the "shell 1" chip and on the row; with the quake closed the agent pane header shows no bar while the row keeps it (aux-closed-hdr-row.png). BEL in a background session: the row glows (bell-all.png).
- 6.5 PASS (new deb). A single pane that is not fullscreen, and a fullscreen pane with two panes in the layout, both draw the frame; the bar sits on the frame's top border and covers no content (single-pane-bar.png, fullscreen-multipane-bar.png). Fullscreen with a single pane draws no frame: the red bar is 2 px (rows 1403-1404 of the 1413 px window, 50 percent wide) and those are the last 2 px of the canvas; the rows below are outside the canvas (fullscreen-single-bar.png). Layout restored to its two panes in the original order.
- 8.3 PASS. Quake shell, window unfocused, level `waiting`: OSC 9, OSC 777 and OSC 99 each give one `Notify` call (titles "test panes 22", "test panes 22 · Deploy", "test panes 22 · Hello"). The same three with the window focused: no `Notify`. Level `none` (set with `settings.set`, restored to `waiting`): no `Notify`.
- 8.4 PASS. 20 OSC 9 in a loop: 2 `Notify` (leading and trailing). `Step 1`, 1 s, `Build finished`: both.
- 8.5 PASS. `9;9;/tmp` and `9;12`: no `Notify`.
- 8.6 PASS. Body `--urgency=critical` arrives as the body string with urgency byte 1 (normal).
- 8.7 PASS. 40 percent on the quake chip and the row, none on the agent pane header (6.4); `;2;` red, `;4;` yellow, `;3;` stripe, `;0;` removes. `99` every 2 s stays at 17 s and 21 s; 13 s after the last update it still shows and at 17 s it is gone (progress-stale.png). (new deb) A second quake shell with `9;4;2;70` on its chip and the row: `quake.shell-close` clears both at once (shell-close-clears.png). `9;4;2;60` on the agent terminal, then `/exit` of Claude Code: the header and row bars are gone within 5 s (agent-exit-clears.png).
- 8.8 PASS. "test pasos" in the background, BEL in its terminal: the row glows at 1, 5 and 9 s and is plain at 11 s (bell-all.png); a second BEL then `session.open` of that session clears it at once (bell-activation.png); BEL in the active session: no glow (bell-active-session.png). (new deb) BEL from the quake shell of "test panes 22" while "test pasos" is active: its row glows and clears after 10 s (bell-aux-shell.png).
- 8.9 recorded. Claude Code (TERM_PROGRAM=ghostty is inherited): during a turn the row shows the moving indeterminate stripe and it clears at the end, so Claude Code emits OSC 9;4 state 3; no OSC toast was seen. The turn end gave one `Notify`, Nergal's own "Claude stopped / completed", and no program notification, so no duplicate (dbus-89-claude.log). Codex turn ending with the window unfocused: two `Notify` calls 0.15 s apart, the OSC 9 program notification ("test pasos" / "done") and Nergal's "Codex stopped / completed", so both show (the design risk). A second Codex turn about 40 s later gave only the program notification, and a second Claude turn gave none: the idle notification did not repeat within that window. A Codex approval request could not be raised: this session's Codex runs with approval `never` and refused to escalate. The approval part is covered by the user's walk row T3 (one notification each for a program notification, a Codex approval and a Claude Code approval, window unfocused).
- 8.10 PASS. Body `a & <b>x</b>` arrives as `a &amp; &lt;b&gt;x&lt;/b&gt;` and the GNOME notification list shows the literal `a & <b>x</b>`; the `--urgency=critical` body shows as plain text in the same list (notification-list.png).

User decision 2026-12-21: the two notifications when a Codex turn ends with the window unfocused (Codex's own OSC 9 "done" and Nergal's "Codex stopped / completed", the risk listed in the design) are accepted as is; no follow-up.
