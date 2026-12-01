## REMOVED Requirements

### Requirement: A closed Codex session stays in the session directory

**Reason**: FRI-637 gives Codex sessions a summary, which this requirement forbade.

**Migration**: Replaced by "A closed Codex session stays in the session directory and is summarized", which keeps every marker and listing rule.

## ADDED Requirements

### Requirement: A closed Codex session stays in the session directory and is summarized

The system SHALL record the directory's transcript marker for a Codex session when a root turn ends (the reported root status moves from `working` to `done` or `idle`) and the session has a bound rollout, with the rollout path as the marker path. Claude Code sessions SHALL keep writing their marker only from the `Stop` hook. A Codex session without a bound rollout SHALL get no marker. A Codex session SHALL be summarized like a Claude Code session: when `get_session` resolves a dirty Codex session with a marker, it SHALL start summary generation with the Codex rollout input of the session-summary capability.

#### Scenario: A Codex turn ends with a bound rollout

- **GIVEN** a live Codex session S whose rollout tail has bound rollout `R`
- **WHEN** S reports root status `working` and then `done`
- **THEN** the marker of S SHALL point to `R` with the time of the report

#### Scenario: A closed Codex session is listed

- **GIVEN** a Codex session S that is not live and whose marker is inside the history window
- **WHEN** another session calls `list_sessions`
- **THEN** S SHALL be listed with `is_live` false

#### Scenario: A Codex session without a bound rollout gets no marker

- **GIVEN** a Codex session S that has not bound a rollout
- **WHEN** S reports root status `working` and then `done`
- **THEN** no marker SHALL be written for S

#### Scenario: A dirty Codex session starts summary generation

- **GIVEN** a Codex session S with a marker and no summary
- **WHEN** an agent calls `get_session` for S
- **THEN** summary generation SHALL start for S with the Codex rollout input
- **AND** the descriptor SHALL be returned without waiting for it

#### Scenario: A Codex session without a marker starts no generation

- **GIVEN** a live Codex session S with no marker
- **WHEN** an agent calls `get_session` for S
- **THEN** no summary generation SHALL start

#### Scenario: Claude Code keeps its Stop-hook marker

- **GIVEN** a live Claude Code session S
- **WHEN** S reports root status `working` and then `done`
- **THEN** the status change SHALL write no marker
