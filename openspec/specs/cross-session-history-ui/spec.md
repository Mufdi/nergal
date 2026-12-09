# cross-session-history-ui Specification

## Purpose
TBD - created by archiving change cross-session-messaging. Update Purpose after archive.

## Requirements

### Requirement: Cross-session history right panel

The system SHALL provide a dedicated right-panel view ("Cross-session") that renders the persistent cross-session message history as a navigable thread list plus thread detail. It SHALL be reachable via a TopBar icon and a keyboard shortcut (bound respecting the `event.code` convention; verify `src/stores/shortcuts.ts` for collisions). The history SHALL be reviewable at any time, independent of whether the involved sessions are still active, until one of its participant sessions is deleted (see cross-session-messaging, "Threads are deleted with their sessions").

#### Scenario: Open the panel and read a past thread

- **WHEN** the user opens the Cross-session panel
- **THEN** it SHALL show the list of threads, and selecting one SHALL show its messages in order

#### Scenario: Thread detail shows provenance

- **WHEN** a thread is open
- **THEN** each message SHALL show its sender session, workspace, timestamp, and a hop indicator, and the thread SHALL show its status (active/closed)

#### Scenario: History survives session closure

- **WHEN** a session that participated in a thread is later closed (its terminal ends) but not deleted
- **THEN** that thread SHALL remain fully viewable in the panel

#### Scenario: Deleting a session removes its threads from the panel

- **GIVEN** the panel lists thread `t1` between sessions `A` and `B`, and session `B`'s row shows the chat icon for `t1`
- **WHEN** session `A` is deleted and the backend emits `crossmsg:threads-deleted` with `{ "thread_ids": ["t1"] }`
- **THEN** the panel SHALL reload its thread list and SHALL no longer list `t1`
- **AND** session `B`'s row SHALL no longer show the chat icon or unread badge for `t1`
- **AND** any session whose open thread was `t1` SHALL return to the thread list
- **AND** a session whose open thread is `t2` SHALL keep it

### Requirement: SessionRow unread badge (human-seen, independent of agent delivery)

The system SHALL show, on a `SessionRow`, one small icon per conversation the session takes part in (at most 3, then `+N`), colored with the other session's color from the shared session color assignment (with 3+ participants, the color of the newest other author; when this session wrote last, the first other participant in sorted order); a conversation with messages to this session that the **user** has not yet seen SHALL show that count on its icon (`unread_by[session]`), and a closed conversation SHALL render its icon dimmed. The 3 shown icons SHALL be ordered unread first, then by last message, and a blink SHALL NOT reorder them (a blinking conversation hidden in `+N` makes the `+N` blink). The badge SHALL track `human_seen_at` only and SHALL clear when the user opens the conversation. It SHALL NOT key off `agent_consumed_at`, and opening the thread SHALL NOT set `agent_consumed_at` — the UI must never cancel a pending agent delivery.

#### Scenario: Badge appears on new message

- **WHEN** a session receives a new cross-session message the user has not seen
- **THEN** its `SessionRow` SHALL show the unread badge

#### Scenario: Badge clears on human view without cancelling delivery

- **WHEN** the user opens the thread
- **THEN** the badge SHALL clear (setting `human_seen_at`), and any pending agent delivery SHALL remain active (its `agent_consumed_at` is untouched)

#### Scenario: One icon per conversation

- **GIVEN** session `A` has conversations with `B` and `C`, and `B`, `C` have different session colors
- **WHEN** the sidebar renders `A`'s row
- **THEN** the row SHALL show two icons, one in `B`'s color and one in `C`'s color

#### Scenario: More than three conversations collapse

- **GIVEN** session `A` has 5 conversations
- **WHEN** the row renders
- **THEN** it SHALL show 3 icons and `+2`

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

### Requirement: New messages blink instead of opening the panel

A new cross-session message SHALL NOT open or switch the right panel. It SHALL make the conversation icon of that conversation blink in the rows of every participant session for 10 seconds, and those rows SHALL glow with the color of the conversation icon for the same time; a second message during the blink SHALL restart the 10 seconds. The per-session open-conversation memory SHALL still update as before. The blink SHALL respect reduced-motion (no animation, a static icon and row highlight for the same 10 seconds).

#### Scenario: Message arrives with the panel closed

- **GIVEN** the right panel is collapsed
- **WHEN** a message arrives in conversation `{A, B}`
- **THEN** the right panel SHALL stay collapsed
- **AND** the `{A, B}` icon SHALL blink and the rows of `A` and `B` SHALL glow for 10 seconds

### Requirement: Clear a session's conversations

On the keyboard-selected session row while the sidebar zone has focus (never a mouse-hovered row), the bare key `X` (`event.code` `KeyX` or `event.key` `x`; no modifiers; not a key repeat; not in an input; not when `e.defaultPrevented`; not while a leader chord is pending — `leader x` opens the Cross-session panel; not while a dialog is open) SHALL clear that session's conversations. With one conversation it SHALL ask "Delete the conversation with <name>?" (confirm/cancel). With several it SHALL show a dialog that lists each conversation by the other session's name plus an "All conversations" option. Confirming SHALL delete, in one transaction, every thread whose participant set equals a chosen conversation (resolved at delete time), for all participants, and SHALL emit `crossmsg:threads-deleted` only when something was deleted. The delete command SHALL be a Tauri command only, never an MCP tool. With no conversation, `X` SHALL show the toast "No conversations to clear" and delete nothing. `X` SHALL also do nothing while the session context menu is open. In the multi-choice dialog, each option SHALL be unique even when two sessions share a name, and "All conversations" SHALL be styled as destructive. The sidebar hint footer SHALL list `X` "clear chats".

#### Scenario: One conversation

- **GIVEN** session `A` has only conversation `{A, B}` with 2 threads
- **WHEN** the user selects `A`'s row, presses `X` and confirms
- **THEN** both threads and their messages SHALL be deleted
- **AND** `B`'s row SHALL no longer show the `{A, B}` icon

#### Scenario: Several conversations, pick one

- **GIVEN** session `A` has conversations with `B` and `C`
- **WHEN** the user presses `X` and picks `C`
- **THEN** only the threads of `{A, C}` SHALL be deleted

#### Scenario: No conversations

- **GIVEN** session `D` has no conversation
- **WHEN** the user presses `X` on `D`'s row
- **THEN** no dialog SHALL open, nothing SHALL be deleted, and the toast "No conversations to clear" SHALL show

#### Scenario: A hovered row with another zone focused is ignored

- **GIVEN** the Plan panel has focus and the mouse rests over session `A`'s row
- **WHEN** the user presses `X`
- **THEN** no clear dialog SHALL open for `A`

#### Scenario: The leader chord wins

- **GIVEN** the sidebar zone has focus with `A` selected
- **WHEN** the user presses the leader and then `X`
- **THEN** the Cross-session panel SHALL open and no clear dialog SHALL open
