## ADDED Requirements

### Requirement: A fresh Codex session is renamed after its first completed turn

Codex has no launch flag for the session name. After a FRESH Codex launch, Nergal SHALL send `/rename <session name>` into the session's PTY through the same idle-delivery path that wakes an idle session for cross-session messages: a bracketed paste, then a submit after a settle, guarded by the per-session in-flight marker so at most one paste happens per idle transition. The rename SHALL be eligible only after the session completes its first turn (the Codex `Stop` hook of that launch). Nergal SHALL read the name from the session row when it sends, and SHALL strip control characters and surrounding whitespace first. An empty name sends nothing.

Nergal SHALL send only when the user's input box is empty, approximated as: the last input Nergal forwarded to that PTY ended with Enter (`\r`), or nothing was forwarded since launch. A keystroke other than a bare Enter counts as an edit, a lone modifier key changes nothing, a paste counts as an edit, and a raw write counts as Enter only when its last byte is `\r`. Alt-screen scroll counts as an edit. A mouse button press counts as an edit when the terminal has mouse reporting on. Enter that accepts a completion popup counts as Enter; this is an accepted limit.

When the rename is not eligible at a `Stop` (draft not empty, session not ready, another paste in flight), it stays pending and the next `Stop` retries. A failed submit also stays pending. The rename is complete only on a confirmed submit. Closing the PTY removes the pending rename, and a relaunch arms a new one that needs its own first `Stop`. A manual rename through `rename_session` removes the pending rename. A resume never arms the rename. When Codex does not trust Nergal's hooks, no `Stop` arrives and no rename happens; this is accepted.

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

#### Scenario: Not sent on resume

- **WHEN** a Codex session launches with `resume_from` set, and a `Stop` arrives
- **THEN** Nergal SHALL NOT write a rename to the PTY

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

- **GIVEN** the draft is empty and the terminal is on the alt screen
- **WHEN** a wheel tick is forwarded, and separately a mouse button press is forwarded with mouse reporting on
- **THEN** the draft SHALL be dirty after each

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
