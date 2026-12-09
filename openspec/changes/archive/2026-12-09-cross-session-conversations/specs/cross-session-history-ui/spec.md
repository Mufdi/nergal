## MODIFIED Requirements

### Requirement: Each session keeps its own open thread

The Cross-session panel SHALL remember, per session, which conversation is open in the detail view (the conversation key: its sorted participant set). After every conversation list load, an entry whose key is no longer listed SHALL be dropped, so a conversation whose threads were deleted or whose participant set changed returns that session to the list. Switching the active session SHALL show that session's open thread, or the thread list when it has none. A live auto-select of a new message's conversation SHALL write only to the entries of that conversation's participants, background sessions included; the `crossmsg:new` payload SHALL carry the thread's `participants` so the key is exact for 3+ participants. A message fetch that resolves for a conversation no longer open in the active session, or that a newer fetch of the same conversation superseded, SHALL be dropped. Permanently closing a session SHALL forget its entry.

#### Scenario: Switching tabs restores each session's thread

- **GIVEN** session A has conversation `{A, B}` open and session C has conversation `{C, D}` open
- **WHEN** the user switches from C back to A
- **THEN** the panel SHALL show conversation `{A, B}`, scrolled to its newest message

#### Scenario: A session without an open thread shows the list

- **GIVEN** session A has conversation `{A, B}` open and session E never opened one
- **WHEN** the user switches to E
- **THEN** the panel SHALL show the conversation list

#### Scenario: Traffic between other sessions does not change the open thread

- **GIVEN** session A is active with conversation `{A, B}` open
- **WHEN** a new message arrives in conversation `{C, D}`
- **THEN** the panel SHALL still show `{A, B}`

#### Scenario: A late fetch for another thread is dropped

- **GIVEN** a message fetch for conversation `{C, D}` started while session C was active
- **WHEN** the user switches to session A (conversation `{A, B}` open) before the fetch resolves
- **THEN** the panel SHALL keep showing `{A, B}`'s messages

#### Scenario: A conversation that disappears returns to the list

- **GIVEN** session A has conversation `{A, B}` open
- **WHEN** a list load no longer contains the key `A|B`
- **THEN** the panel SHALL show the conversation list for session A

## ADDED Requirements

### Requirement: Conversations group the threads of the same sessions

The panel list SHALL show one row per conversation. A conversation SHALL be every thread whose participant set is equal (order ignored). Its status SHALL be `active` when any of its threads is active, else `closed`. Rows SHALL be sorted by the time of their last message, newest first. Opening a conversation SHALL mark every one of its threads human-seen, and a row SHALL show an unread dot while any of its threads has an unseen message.

#### Scenario: Two threads of one pair make one row

- **GIVEN** threads `t1` (closed) and `t2` (active) both have participants `{A, B}`
- **WHEN** the panel list renders
- **THEN** it SHALL show one row for `{A, B}` with status `active`

#### Scenario: A different set is a different row

- **GIVEN** thread `t1` has participants `{A, B}` and thread `t3` has `{A, C}`
- **WHEN** the panel list renders
- **THEN** it SHALL show two rows

### Requirement: Conversation row content

Each row SHALL show the name of every participant, the other participants first and the active session last (liveness from the same live-session set as the colors), a liveness dot per participant (filled when its session has a live terminal), the relative time of the conversation's last message, and one summary line. The summary line SHALL be a preview of the last message (first 120 characters counted as Unicode scalar values, newlines collapsed) while the conversation is active, and the newest non-empty thread summary when it is closed; with no summary it SHALL fall back to the preview. Tooltips SHALL give the absolute time and the full participant names.

#### Scenario: Active conversation previews the last message

- **GIVEN** the last message of conversation `{A, B}` is "Deploy finished, tests green" and a thread is active
- **WHEN** session `A` is active and the row renders
- **THEN** the row SHALL show the names `B, A`, one liveness dot for each, the last message time and the line "Deploy finished, tests green"

#### Scenario: A group conversation lists every participant

- **GIVEN** conversation `{A, B, C}` and session `A` is active
- **WHEN** the row renders
- **THEN** the row SHALL show the names `B, C, A` and three liveness dots

#### Scenario: Closed conversation shows the summary

- **GIVEN** every thread of `{A, B}` is closed and the newest has summary "Agreed on the schema"
- **WHEN** the row renders
- **THEN** the summary line SHALL read "Agreed on the schema"

### Requirement: Conversation detail

Opening a conversation SHALL show the messages of all its threads, the backend resolving the threads from the conversation key at fetch time. Threads SHALL be ordered by their last message, oldest first, so the newest message is always at the bottom, with a separator before each thread that shows when the thread started and its status, plus its summary when closed. The view SHALL open scrolled to the newest message. A new message SHALL keep the view at the bottom only when it was already within 8 px of the bottom. Own messages SHALL use a stronger primary background than today; a received message SHALL use a tinted background of its sender's session color. Every message SHALL show its local clock time (`HH:MM`, 24 h) in its footer, before the delivery status on own messages.

#### Scenario: Opens at the newest message

- **GIVEN** a conversation with 40 messages across 2 threads
- **WHEN** the user opens it
- **THEN** the newest message SHALL be visible and the view SHALL be scrolled to the bottom
- **AND** one separator SHALL precede each of the 2 threads

#### Scenario: A message shows its clock time

- **GIVEN** an own message created at 15:32 local time and seen by the human
- **WHEN** the detail renders
- **THEN** its footer SHALL read `15:32 · ✓✓ seen`

### Requirement: Session colors

The system SHALL give each live session (a session with a live terminal, as reported by the backend; the backend SHALL emit `session:liveness` whenever the live set changes, including when a deleted session is forgotten) one color from a fixed palette of 8. A session SHALL keep its color while it stays live. A session that becomes live SHALL take the lowest free palette slot; at startup, sessions that are already live take slots in sidebar order (workspace order, then session order). No two live sessions SHALL share a color while there are 8 or fewer; past 8, the extra sessions SHALL reuse slots in the same lowest-first order. A session that stops being live SHALL free its slot and use a neutral muted color. The assignment SHALL be one shared source used by the cross-session panel and the sidebar. The palette SHALL be documented in `docs/design.md` §1.2.

#### Scenario: Three live sessions get three colors

- **GIVEN** live sessions `A`, `B`, `C` in sidebar order and a non-live session `D`
- **WHEN** colors are first assigned
- **THEN** `A`, `B`, `C` SHALL get palette slots 1, 2 and 3
- **AND** `D` SHALL get the neutral color

#### Scenario: Colors stay put when another session changes

- **GIVEN** `A` has slot 1 and `C` has slot 3, and `B` (slot 2) stops being live
- **WHEN** session `E` becomes live
- **THEN** `A` SHALL keep slot 1, `C` SHALL keep slot 3, and `E` SHALL take slot 2

#### Scenario: No repeats up to the palette size

- **GIVEN** 8 live sessions
- **WHEN** colors are assigned
- **THEN** all 8 colors SHALL be different

### Requirement: Go to the other session

In the conversation detail, the bare key `G` (`event.code` `KeyG` or `event.key` `g`, since WebKitGTK may leave `code` empty; no modifiers including Shift; not in an input; target inside the panel zone; not when `e.defaultPrevented` or a leader chord is pending) SHALL switch to the other participant's session through the same open path the sidebar uses (transcript for a completed session, resume for an idle one). With exactly one other participant it SHALL switch at once. With several other participants it SHALL open a dialog that lists each of them (name and session color; `↑/↓` move, `Enter` goes, `Esc` cancels) and switch to the one picked. The detail header SHALL show the `G` hint with the target's name when there is one other participant, and the label "go to…" when there are several.

#### Scenario: G jumps to the other side

- **GIVEN** session `A` is active, the detail of conversation `{A, B}` is open and `B` is idle or running
- **WHEN** the user presses `G`
- **THEN** session `B` SHALL become the active session

#### Scenario: G on a completed session opens its transcript

- **GIVEN** the other session `B` is completed
- **WHEN** the user presses `G`
- **THEN** `B`'s transcript tab SHALL open, as from the sidebar

#### Scenario: G in a group conversation asks where to go

- **GIVEN** session `A` is active and the detail of conversation `{A, B, C}` is open
- **WHEN** the user presses `G`
- **THEN** a dialog SHALL list `B` and `C` and no session SHALL switch yet
- **AND** picking `C` and pressing `Enter` SHALL make `C` the active session

### Requirement: Keyboard hints in the panel

The panel SHALL show a fixed `HintBar` footer (hidden only when the panel is narrower than the hint width band allows): in the list `↑/↓` move and `Enter` open; in the detail `Backspace` back, `↑/↓` scroll and `G` go to session.

#### Scenario: Detail hints

- **WHEN** a conversation detail is open
- **THEN** the footer SHALL show `Backspace`, `↑/↓` and `G` with their labels
