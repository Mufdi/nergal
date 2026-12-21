## MODIFIED Requirements

### Requirement: A fresh Codex session is renamed after its first completed turn

Codex has no launch flag for the session name. After a FRESH Codex launch, Nergal SHALL send `/rename <session name>` into the session's PTY through the same idle-delivery path that wakes an idle session for cross-session messages: a bracketed paste, then a submit after a settle, guarded by the per-session in-flight marker so at most one paste happens per idle transition. The rename SHALL be eligible only after the session completes its first turn (the Codex `Stop` hook of that launch). Nergal SHALL read the name from the session row when it sends, and SHALL strip control characters and surrounding whitespace first. An empty name sends nothing.

Nergal SHALL send only when the user's input box is empty, approximated as: the last input Nergal forwarded to that PTY ended with Enter (`\r`), or nothing was forwarded since launch. A keystroke other than a bare Enter counts as an edit, a lone modifier key changes nothing, a paste counts as an edit, and a raw write counts as Enter only when its last byte is `\r`. Alt-screen scroll counts as an edit only when the terminal has mouse reporting off, because only then does a wheel tick reach the agent as Up or Down keys, which can recall history into the input box; with mouse reporting on the wheel reaches the agent as a mouse report and changes nothing. A mouse button press never counts as an edit: it writes a mouse report or nothing, never text. A click that makes the agent insert text by itself (picking a suggestion) is not seen; this is an accepted limit. Enter that accepts a completion popup counts as Enter; this is an accepted limit.

When the rename is not eligible at a `Stop` (draft not empty, session not ready, another paste in flight), it stays pending and the next `Stop` retries. A failed submit also stays pending. The rename is complete only on a confirmed submit. Closing the PTY removes the pending rename, and a relaunch arms a new one that needs its own first `Stop`. A manual rename through `rename_session` removes the pending rename. For a live Codex session the backend `rename_session` also delivers `/rename <name>` through the same path (paste, then a separate settled submit, same readiness, draft and in-flight guards); when a guard fails, the manual rename becomes the pending rename, replaces any pending launch rename, and the next eligible `Stop` delivers it. A resume arms the rename only when `codex_rename_pending` is set; the flag is stored in the database, set by a manual rename of a Codex session that is not live or whose live delivery is blocked, cleared by a confirmed submit, and kept by a failed submit, a blocked drain and a teardown. When Codex does not trust Nergal's hooks, no `Stop` arrives and no rename happens; this is accepted.

#### Scenario: Rename after the first Stop with an empty draft

- **GIVEN** a fresh Codex launch of a session named `fix login`, and the last forwarded input was Enter
- **WHEN** the first `Stop` arrives
- **THEN** Nergal SHALL paste `/rename fix login` into the PTY and submit it after the settle through the idle-delivery path
- **AND** after the submit is confirmed the rename SHALL no longer be pending

#### Scenario: Deferred while the draft is dirty

- **GIVEN** a fresh Codex launch, and the user typed `abc` after their last Enter
- **WHEN** the first `Stop` arrives
- **THEN** Nergal SHALL NOT write anything to the PTY
- **AND** the rename SHALL stay pending

#### Scenario: Retried at the next Stop

- **GIVEN** the rename is pending because the draft was dirty
- **WHEN** the user presses Enter, and a second `Stop` arrives
- **THEN** Nergal SHALL send the rename at that second `Stop`

#### Scenario: Not sent before the first Stop

- **GIVEN** a fresh Codex launch with an empty draft
- **WHEN** the rename drain runs from a source other than a `Stop` of this launch, such as a readiness poll
- **THEN** Nergal SHALL NOT write a rename to the PTY

#### Scenario: Not sent on resume unless a rename is pending

- **GIVEN** a Codex session whose `codex_rename_pending` flag is not set
- **WHEN** it launches with `resume_from` set, and a `Stop` arrives
- **THEN** Nergal SHALL NOT write a rename to the PTY

#### Scenario: A resume with a pending rename arms it

- **GIVEN** a Codex session whose `codex_rename_pending` flag is set and whose stored name is `later`
- **WHEN** it launches with a resume of its own thread, and the first `Stop` arrives with an empty draft
- **THEN** Nergal SHALL paste `/rename later` and submit it through the idle-delivery path, with the same guards as a fresh launch

#### Scenario: Renaming a Codex session that is not live marks the rename pending

- **GIVEN** a Codex session with no live PTY
- **WHEN** the user renames it to `new name`
- **THEN** the stored name SHALL change and `codex_rename_pending` SHALL be set
- **AND** Nergal SHALL NOT paste anything

#### Scenario: A blocked rename of a live Codex session is also pending in the database

- **GIVEN** a live Codex session whose draft is not empty
- **WHEN** the user renames it to `later`
- **THEN** the in-memory pending rename SHALL exist and `codex_rename_pending` SHALL be set, so a Nergal restart keeps it

#### Scenario: A confirmed delivery clears the pending flag

- **GIVEN** `codex_rename_pending` is set and the rename was pasted
- **WHEN** the submit is confirmed and no newer rename was armed during the settle
- **THEN** `codex_rename_pending` SHALL be cleared

#### Scenario: A failed submit, a blocked drain or a teardown keeps the pending flag

- **GIVEN** `codex_rename_pending` is set
- **WHEN** the submit fails, or the drain is blocked by a dirty draft, or the session's PTY is closed
- **THEN** `codex_rename_pending` SHALL stay set

#### Scenario: A later manual rename while pending keeps it pending with the latest name

- **GIVEN** a Codex session that is not live and was renamed to `first`
- **WHEN** the user renames it to `second`, then resumes it and the first `Stop` arrives
- **THEN** `codex_rename_pending` SHALL be set after the second rename
- **AND** Nergal SHALL paste `/rename second`

#### Scenario: A resume that fell back to a fresh launch with a pending rename

- **GIVEN** `codex_rename_pending` is set and a resume request resolved to no thread id
- **WHEN** the launch is decided
- **THEN** the arm decision for a resume SHALL be false

#### Scenario: Claude Code sessions never set the flag

- **GIVEN** a Claude Code session that is not live
- **WHEN** the user renames it
- **THEN** `codex_rename_pending` SHALL stay unset

#### Scenario: Sent at most once

- **GIVEN** the rename was sent at the first `Stop`
- **WHEN** a second and a third `Stop` arrive with an empty draft
- **THEN** Nergal SHALL NOT send another rename

#### Scenario: A relaunch of the same session re-arms

- **GIVEN** a Codex session whose rename was sent, and whose PTY then closed
- **WHEN** the user starts it fresh again
- **THEN** the rename SHALL be armed again and wait for the first `Stop` of the new launch

#### Scenario: Draft state follows the last input

- **WHEN** the forwarded inputs are, in order, `a`, `b`, a bare Enter, then Shift+Enter
- **THEN** after the bare Enter the draft SHALL be empty
- **AND** after Shift+Enter the draft SHALL be dirty

#### Scenario: Lone modifier keys do not dirty the draft

- **GIVEN** the draft is empty
- **WHEN** a lone Shift keydown is forwarded
- **THEN** the draft SHALL stay empty

#### Scenario: Nergal's own pastes follow the same rule

- **WHEN** Nergal pastes text without submit, then writes a lone `\r`
- **THEN** the draft SHALL be dirty after the paste and empty after the `\r`

#### Scenario: Scroll and mouse writes dirty the draft

- **GIVEN** the draft is empty, the terminal is on the alt screen, mouse reporting is off and application cursor keys are off
- **WHEN** a wheel tick up is forwarded
- **THEN** every byte the PTY receives SHALL be part of an Up key `ESC [ A`, and the draft SHALL be dirty

#### Scenario: Wheel and click with mouse reporting on keep the draft empty

- **GIVEN** the draft is empty, the terminal is on the alt screen and mouse reporting is on with SGR encoding
- **WHEN** a wheel tick up at column 10, row 5 is forwarded, then a left button press at the same cell
- **THEN** the PTY SHALL receive `ESC [ < 64 ; 11 ; 6 M` for the wheel and `ESC [ < 0 ; 11 ; 6 M` for the click, and the draft SHALL stay empty after each

#### Scenario: A dirty draft stays dirty after a click

- **GIVEN** the user typed `abc` after their last Enter and mouse reporting is on
- **WHEN** a left button press is forwarded
- **THEN** the draft SHALL still be dirty

#### Scenario: Mouse without reporting does not dirty the draft

- **GIVEN** the draft is empty and mouse reporting is off
- **WHEN** a mouse button press and a mouse move are forwarded
- **THEN** the draft SHALL stay empty

#### Scenario: Deferred when another paste is in flight

- **GIVEN** the rename is eligible, and a cross-session or worktree-outcome wake holds the in-flight marker for the session
- **WHEN** the `Stop` handler runs the rename drain
- **THEN** Nergal SHALL NOT paste the rename
- **AND** the rename SHALL stay pending

#### Scenario: Deferred when the session is not ready for a wake

- **GIVEN** the rename is eligible and `ready_for_wake` is false
- **WHEN** the `Stop` handler runs the rename drain
- **THEN** Nergal SHALL NOT paste the rename and it SHALL stay pending

#### Scenario: A failed submit stays pending

- **GIVEN** the rename was pasted
- **WHEN** the deferred submit fails
- **THEN** the in-flight marker SHALL be cleared and the rename SHALL stay pending for the next `Stop`

#### Scenario: A teardown removes the pending rename

- **GIVEN** the rename is pending for PTY `p1`
- **WHEN** the session's PTY is closed and the session is started fresh again as PTY `p2`
- **THEN** only the new arm for `p2` SHALL exist, and it SHALL need its own first `Stop`

#### Scenario: A manual rename removes the pending rename

- **GIVEN** the rename is pending
- **WHEN** the backend `rename_session` command runs for that session
- **THEN** the rename SHALL no longer be pending

#### Scenario: Untrusted hooks give no rename (walk only)

- **GIVEN** Codex does not trust Nergal's hooks
- **WHEN** the session completes turns
- **THEN** no `Stop` arrives and Nergal SHALL NOT paste a rename

#### Scenario: Manual rename of a live Codex session uses paste plus a separate submit

- **GIVEN** a live, idle Codex session with an empty draft and no paste in flight
- **WHEN** the user renames it to `new name` in the sidebar
- **THEN** the stored name SHALL change to `new name`
- **AND** Nergal SHALL paste `/rename new name` and submit it after the settle through the idle-delivery path
- **AND** the frontend SHALL NOT write `/rename new name\r` as one raw write

#### Scenario: A manual Codex rename that cannot be delivered becomes pending

- **GIVEN** a live Codex session whose draft is not empty, or whose paste marker is held, with a launch rename still pending
- **WHEN** the user renames it to `later` in the sidebar
- **THEN** the stored name SHALL change and Nergal SHALL NOT paste anything now
- **AND** a single pending rename SHALL exist, replacing the launch rename
- **AND** at the next `Stop` with an empty draft, no paste in flight and a ready session, Nergal SHALL paste `/rename later` and submit it

#### Scenario: Claude Code manual rename is unchanged

- **WHEN** the user renames a live Claude Code session in the sidebar
- **THEN** the frontend SHALL write `/rename <name>\r` as it does today
