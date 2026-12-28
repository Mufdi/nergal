## ADDED Requirements

### Requirement: The search index follows the stored summaries

The system SHALL keep a search index derived from the stored summaries. Creating, regenerating or deleting a summary SHALL update the index in the same transaction, whichever path made the change, cascades included. The index SHALL never change a stored summary.

The first start after an upgrade SHALL fill the index from every stored summary.

#### Scenario: A regenerated summary replaces the indexed text

- **GIVEN** session `s1` with the summary `Fixed the toast`, which a search for `toast fixed` returns
- **WHEN** its summary is regenerated as `Built the quake terminal`
- **THEN** a search for `terminal quake`, a word order that only the index matches, returns exactly `s1`
- **AND** a search for `toast` returns an empty result list

#### Scenario: Deleting sessions empties their index entries

- **GIVEN** sessions `s1`, `s2` and `s3` with one summary each, where `s3` is the only session of workspace `ws2`
- **WHEN** session `s1` is deleted, and then workspace `ws2` is deleted
- **THEN** the index holds exactly one entry, for `s2`

#### Scenario: An upgrade indexes existing summaries

- **GIVEN** a database from before the index, where `s1` has the summary `Fixed the toast` with model `m1`, token cost 12 and covered activity time 100
- **WHEN** the upgrade runs, and then runs a second time
- **THEN** a search for `toast fixed` returns exactly `s1`
- **AND** the index holds exactly one entry
- **AND** the stored summary, model, token cost and time of `s1` are unchanged
