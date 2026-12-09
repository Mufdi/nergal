## MODIFIED Requirements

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


## ADDED Requirements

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
