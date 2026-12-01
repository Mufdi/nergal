## MODIFIED Requirements

### Requirement: Resume follows Claude Code continuations

A transcript holds conversation when it has at least one top-level row of type `user` or `assistant`; a transcript with only metadata rows (for example `ai-title` and `agent-name`) is a stub. When the stored conversation's transcript ends with a `continued-in` record whose `continuedInSessionId` is a valid conversation id with a transcript that holds conversation, the session SHALL resume that continuation instead, following a chain of continuations to its last link that holds conversation. A continuation that is a stub, is missing or has an invalid id, and a cycle, SHALL leave the resume on the last conversation reached that holds conversation. When the stored conversation's own transcript is a stub, the session SHALL resume its predecessor: the transcript in the same project directory whose last `continued-in` names the stored id, following predecessors until one holds conversation. When no predecessor exists, the session SHALL resume the stored id.

#### Scenario: Continued conversation resumes its continuation

- **GIVEN** a session whose stored conversation `A` ends with `continued-in` → `B`, and `B` has a transcript with a `user` row
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `B`

#### Scenario: A stub continuation is not followed

- **GIVEN** a session whose stored conversation `A` has `user` rows and ends with `continued-in` → `B`, and `B` has a transcript with only an `ai-title` row and an `agent-name` row
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `A`

#### Scenario: A stored stub resumes its predecessor

- **GIVEN** a session whose stored conversation is `B`, whose transcript has only metadata rows, and conversation `A` has `user` rows and ends with `continued-in` → `B`
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `A`

#### Scenario: A stored stub without a predecessor is kept

- **GIVEN** a session whose stored conversation `B` has a transcript with only metadata rows and no transcript names `B` in a `continued-in` record
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `B`
