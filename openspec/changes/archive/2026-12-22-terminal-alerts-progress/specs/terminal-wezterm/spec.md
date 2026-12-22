## ADDED Requirements

### Requirement: Terminal alerts reach Nergal
Every terminal SHALL install an alert handler on its wezterm-term `Terminal` for BEL, and SHALL read toast notifications from the parsed actions: OSC 9 (including text that contains `;`), OSC 777;notify and OSC 99. Each alert SHALL carry the terminal key (`<session>` for the agent terminal, `<session>::<shell>` for an auxiliary shell, `free::<shell>` for a free shell pane), the owning session id (`null` for a free shell) and the pty id. Toast text SHALL have control characters and invisible format characters (bidi controls such as U+202E, zero-width characters, the byte order mark) removed; the title SHALL be cut to 80 characters and the body to 400. A toast whose title and body are both empty after cleaning SHALL be dropped. An OSC 9 whose whole text is a number from 1 to 12 is a ConEmu command, not a notification, and SHALL be dropped; so SHALL `OSC 9;<n>;...` for `n` from 1 to 12 except 4. The body of OSC 777;notify SHALL keep `;` characters after the title. A toast from the agent terminal of a Claude Code session SHALL be dropped, because Claude Code notifies through Nergal hooks (`Notification`, `Stop`, plan and question hooks). A toast from the agent terminal of a Codex session SHALL be kept: Codex installs no `Notification` or permission hook, so its OSC 9 approval request is the only signal. Toasts from auxiliary shells and free shells SHALL be kept. BEL and progress SHALL apply to every terminal.

#### Scenario: OSC 9 becomes a program notification
- **GIVEN** an auxiliary shell `S1::x1` of session `S1`
- **WHEN** the PTY output contains `ESC ] 9 ; Build finished BEL`
- **THEN** the terminal SHALL report one notify alert with no title, body `Build finished`, terminal key `S1::x1` and owner `S1`

#### Scenario: OSC 777 notify carries a title
- **WHEN** a shell terminal receives `ESC ] 777 ; notify ; Deploy ; Done in 12s BEL`
- **THEN** it SHALL report one notify alert with title `Deploy` and body `Done in 12s`

#### Scenario: OSC 777 body keeps semicolons
- **WHEN** a shell terminal receives `ESC ] 777 ; notify ; Deploy ; step 1; step 2 BEL`
- **THEN** the body SHALL be `step 1; step 2`

#### Scenario: OSC 9 text with a semicolon is kept whole
- **WHEN** a shell terminal receives `ESC ] 9 ; step 1; step 2 BEL`
- **THEN** it SHALL report one notify alert with body `step 1; step 2`

#### Scenario: ConEmu commands are not notifications
- **WHEN** a shell terminal receives `ESC ] 9 ; 9 ; /srv/app BEL`, `ESC ] 9 ; 12 BEL`, `ESC ] 9 ; 5 BEL` and `ESC ] 9 ; 1 ; 100 BEL`
- **THEN** it SHALL report no notify alert

#### Scenario: Control characters are removed
- **WHEN** a shell terminal receives an OSC 9 whose body is `ok`, TAB, `done`, DEL (0x7f)
- **THEN** the reported body SHALL be `okdone`

#### Scenario: Long text is cut
- **WHEN** an OSC 777 notify carries a 200-character title and a 1000-character body
- **THEN** the reported title SHALL have 80 characters and the body 400

#### Scenario: Claude Code terminal toasts are dropped
- **GIVEN** the agent terminal of a Claude Code session
- **WHEN** it receives `ESC ] 9 ; Needs input BEL`, an OSC 777 notify and an OSC 99 notification
- **THEN** no notify alert SHALL be emitted to the frontend
- **AND** a BEL and an `OSC 9;4;1;50` on the same terminal SHALL still be emitted

#### Scenario: Codex terminal toasts are kept
- **GIVEN** the agent terminal of a Codex session
- **WHEN** it receives `ESC ] 9 ; approval-requested BEL`
- **THEN** one notify alert SHALL be emitted to the frontend

#### Scenario: Free shell has no owner
- **WHEN** the terminal `free::x9` receives `ESC ] 9 ; Done BEL`
- **THEN** the notify alert SHALL carry owner `null` and terminal key `free::x9`

### Requirement: Alerts are limited with a trailing edge
The terminal SHALL apply flood limits when alerts are drained, from a drain loop that wakes at the next deadline, so a held alert is delivered even when no more PTY bytes arrive. Notify alerts SHALL pass at most one per 2 seconds per terminal: the first passes at once, later ones in the window replace one held alert, and the held alert (the newest) SHALL pass when the window ends. Bell alerts SHALL pass at most one per second, extras dropped. Progress alerts SHALL pass at most one per 100 ms whatever their type: the first outside the window passes at once, any later event, a state change or a removal included, replaces the held one, and the held event (the newest) SHALL pass when the window ends. Not-yet-drained raw progress events SHALL be coalesced the same way, so a flood cannot grow the queue. The final drain after the terminal closes SHALL release every held and every not-yet-drained toast at once, in order, before the progress removal, and SHALL discard a held progress update.

#### Scenario: Burst keeps the last toast
- **WHEN** a shell terminal receives `ESC ] 9 ; Step 1 done BEL` at t=0 and `ESC ] 9 ; Build finished BEL` at t=1.0 s
- **THEN** it SHALL pass `Step 1 done` at t=0 and `Build finished` at t=2.0 s, and nothing else

#### Scenario: Twenty toasts in one second
- **WHEN** a shell terminal receives 20 OSC 9 toasts within 1 second
- **THEN** it SHALL pass exactly two: the first at once and the last at the end of the 2-second window

#### Scenario: Bell burst is debounced
- **WHEN** 50 BEL bytes arrive within 200 ms
- **THEN** the terminal SHALL pass one bell alert

#### Scenario: A removal replaces the held update
- **WHEN** a terminal receives `ESC ] 9 ; 4 ; 1 ; 99 BEL` at t=0, `ESC ] 9 ; 4 ; 1 ; 100 BEL` at t=10 ms and `ESC ] 9 ; 4 ; 0 BEL` at t=20 ms
- **THEN** the alerts SHALL be 99 at t=0 and the removal at t=100 ms, and nothing SHALL pass after the removal

#### Scenario: A state change replaces the held update
- **WHEN** a terminal receives `ESC ] 9 ; 4 ; 1 ; 50 BEL` at t=0, `ESC ] 9 ; 4 ; 1 ; 60 BEL` at t=10 ms and `ESC ] 9 ; 4 ; 2 BEL` at t=20 ms
- **THEN** the alerts SHALL be 50 at t=0 and the error state at t=100 ms, and nothing SHALL pass after it

#### Scenario: Alternating states cannot flood
- **WHEN** a terminal receives 1000 alternations of `ESC ] 9 ; 4 ; 3 BEL` and `ESC ] 9 ; 4 ; 0 BEL` within 50 ms, ending with the removal
- **THEN** at most 2 progress alerts SHALL pass and the last SHALL be the removal

#### Scenario: Toasts not yet drained pass when the terminal closes
- **WHEN** a shell terminal receives two OSC 9 toasts within 100 ms, no drain runs between them, and its PTY closes
- **THEN** the final drain SHALL pass both toasts in order, then the progress removal if a state existed, with no wait for the 2-second window

#### Scenario: Fast progress ends on the last value
- **WHEN** 100 sequences `ESC ] 9 ; 4 ; 1 ; N BEL` with N from 1 to 100 arrive within 50 ms and no more bytes follow
- **THEN** the terminal SHALL pass at most 2 progress alerts
- **AND** the last passed alert SHALL have percent 100 within 150 ms of the last byte

### Requirement: OSC 99 basic notifications
The terminal SHALL parse OSC 99 (kitty desktop notifications) as `ESC ] 99 ; <metadata> ; <payload> ST`. Metadata is colon-separated `key=value` pairs; unknown keys (`u`, `f`, `t`, `w`, `n`, `s`, `o`, `a`, `c` and others) SHALL be tolerated and have no effect. A sequence with `p` absent or `p=title` SHALL set the title; `p=body` SHALL set the body. A payload with `e=1` SHALL be decoded from base64 as UTF-8; an invalid one SHALL be ignored. Chunks that share an `i` value and carry `d=0` SHALL be held and joined with the next sequence of that `i`; the notification SHALL pass on the sequence without `d=0`. At most one chunk SHALL stay held per terminal, for at most 2 seconds, and the held title and body SHALL each be cut to the 80 and 400 character limits as chunks arrive. A sequence with `p` other than `title` or `body` (for example `p=?`, `p=close`, `p=buttons`, `p=icon`) SHALL be ignored, and the terminal SHALL write nothing to the PTY for any OSC 99. The payload MAY contain `;`.

#### Scenario: Title only
- **WHEN** a shell terminal receives `ESC ] 99 ; ; Hello world ST`
- **THEN** it SHALL report one notify alert with title `Hello world` and an empty body

#### Scenario: Held chunks stay bounded
- **WHEN** a shell terminal receives 50 chunks `ESC ] 99 ; i=1:d=0:p=title ; <500 characters> ST` and 50 body chunks of 2000 characters
- **THEN** the held text SHALL not exceed 80 title characters and 400 body characters

#### Scenario: Title chunk then body chunk
- **WHEN** a shell terminal receives `ESC ] 99 ; i=7:d=0:p=title ; Tests ST` then `ESC ] 99 ; i=7:p=body ; 3 failed ST`
- **THEN** it SHALL report exactly one notify alert with title `Tests` and body `3 failed`

#### Scenario: Base64 payload
- **WHEN** a shell terminal receives `ESC ] 99 ; e=1 ; SGVsbG8= ST`
- **THEN** it SHALL report one notify alert with title `Hello`

#### Scenario: Payload with a semicolon and unknown keys
- **WHEN** a shell terminal receives `ESC ] 99 ; u=1:a=-focus:o=unfocused ; a;b ST`
- **THEN** the reported title SHALL be `a;b`

#### Scenario: Unsupported forms are ignored
- **WHEN** a shell terminal receives `ESC ] 99 ; i=1:p=? ; ST` or `ESC ] 99 ; p=buttons ; Yes ST` or `ESC ] 99 ; e=1 ; !!! ST`
- **THEN** it SHALL report no notify alert and write nothing to the PTY

#### Scenario: A stale chunk is dropped
- **GIVEN** a title chunk `i=7:d=0:p=title` arrived 3 seconds ago
- **WHEN** `ESC ] 99 ; i=7:p=body ; late ST` arrives
- **THEN** the terminal SHALL report a notify alert with body `late` and no title

### Requirement: BEL raises a bell signal
A BEL byte (0x07) outside an OSC string SHALL raise a bell alert for the terminal. The terminal SHALL NOT play a sound.

#### Scenario: One bell
- **WHEN** the PTY output contains a single `0x07`
- **THEN** the terminal SHALL report one bell alert

#### Scenario: BEL that ends an OSC is not a bell
- **WHEN** a session is fed `ESC ] 0 ; title BEL` through `advance_bytes`
- **THEN** it SHALL report no bell alert

### Requirement: OSC 9;4 progress parsing
The terminal SHALL parse the ConEmu and Windows Terminal progress sequence `ESC ] 9 ; 4 ; <st> ; <pr> ST` and keep one progress state per terminal. `st` 0 SHALL remove the state. `st` 1 SHALL set a normal state with `pr` as percent, clamped to 0..=100, with a missing `pr` read as 0. `st` 2 SHALL set an error state, `st` 3 an indeterminate state with no percent, and `st` 4 a paused state. For `st` 2 and 4 a missing `pr` SHALL keep the previous percent, or 0 when there is none. An unknown `st` or a `pr` that is not a number SHALL be ignored. A progress sequence SHALL NOT produce a notification. A removal with no state SHALL produce no alert. A sequence that repeats the current state SHALL be reported again when 5 seconds passed since the last report, so the frontend can tell the program is alive.

#### Scenario: Normal progress
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 1 ; 40 BEL`
- **THEN** the progress state SHALL be normal with percent 40
- **AND** no notify alert SHALL be reported

#### Scenario: Percent is clamped
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 1 ; 250 BEL`
- **THEN** the percent SHALL be 100

#### Scenario: Indeterminate
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 3 BEL`
- **THEN** the progress state SHALL be indeterminate with no percent

#### Scenario: Error keeps the previous percent
- **GIVEN** the progress state is normal with percent 60
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 2 BEL`
- **THEN** the state SHALL be error with percent 60

#### Scenario: Remove
- **GIVEN** the progress state is paused with percent 30
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 0 BEL`
- **THEN** the terminal SHALL have no progress state
- **AND** a removal alert SHALL be reported

#### Scenario: Removal with no state is silent
- **GIVEN** the terminal has no progress state
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 0 BEL` at every prompt
- **THEN** no alert SHALL be reported

#### Scenario: Invalid forms are ignored
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 9 ; 10 BEL` or `ESC ] 9 ; 4 ; 1 ; abc BEL`
- **THEN** the progress state SHALL not change

#### Scenario: Unchanged state is repeated as a heartbeat
- **GIVEN** the state is normal with percent 99, reported at t=0
- **WHEN** the same sequence arrives at t=2 s and at t=6 s
- **THEN** the terminal SHALL report nothing at t=2 s and one alert at t=6 s

#### Scenario: Exit clears progress
- **GIVEN** the progress state is normal with percent 80
- **WHEN** the PTY of that terminal closes
- **THEN** a removal alert SHALL be reported even for an agent terminal
