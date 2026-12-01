## ADDED Requirements

### Requirement: A closed Codex session stays in the session directory

The system SHALL record the directory's transcript marker for a Codex session when a root turn ends (the reported root status moves from `working` to `done` or `idle`) and the session has a bound rollout, with the rollout path as the marker path. Claude Code sessions SHALL keep writing their marker only from the `Stop` hook. A Codex session without a bound rollout SHALL get no marker. The system SHALL NOT generate a summary for a Codex session: `get_session` SHALL return its descriptor with `summary` null and SHALL NOT start summary generation, because the summarizer reads raw transcript bytes and has no rollout-aware path.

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

#### Scenario: A Codex session is never summarized

- **GIVEN** a Codex session S with a marker and no summary
- **WHEN** an agent calls `get_session` for S
- **THEN** the descriptor SHALL be returned with `summary` null and no summary generation SHALL start

#### Scenario: Claude Code keeps its Stop-hook marker

- **GIVEN** a live Claude Code session S
- **WHEN** S reports root status `working` and then `done`
- **THEN** the status change SHALL write no marker
