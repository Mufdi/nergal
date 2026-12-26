## ADDED Requirements

### Requirement: Artifact tabs follow the order of the change's schema

The spec panel SHALL show one tab for each top-level Markdown file of an active or archived change, and one `Specs` tab for its capability specs. When `schemas/<name>/schema.yaml` in the OpenSpec directory is readable for the schema that `.openspec.yaml` names, the declared artifacts SHALL come first, in that order, and every other tab SHALL follow in the default order. The schema `spec-driven-impl` is the exception: it uses the default order.

#### Scenario: Spec-lean change shows its tabs in schema order

- **GIVEN** an active change with `schema: spec-lean`, the files `proposal.md`, `plan.md`, `tasks.md` and `specs/cap/spec.md`
- **AND** a definition that declares `proposal.md`, `specs/**/*.md`, `plan.md`, `tasks.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `specs`, `plan`, `tasks`

#### Scenario: Custom schema sets its own order

- **GIVEN** a change with `schema: "research-first"` and the files `proposal.md`, `research.md`, `tasks.md`
- **AND** a definition that declares `research.md`, `proposal.md`, `tasks.md`
- **WHEN** the change is listed
- **THEN** its tabs are `research`, `proposal`, `tasks`

#### Scenario: Files outside the schema stay reachable

- **GIVEN** a spec-lean change with `proposal.md`, `plan.md`, `tasks.md`, `specs/a/spec.md`, `README.md` and `design.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `specs`, `plan`, `tasks`, `design`, `README`

#### Scenario: Missing artifact has no tab

- **GIVEN** a spec-lean change with only `proposal.md` and `tasks.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `tasks`

#### Scenario: Archived change follows its schema

- **GIVEN** a change under `changes/archive/` with `schema: spec-lean`, the files `proposal.md`, `plan.md`, `tasks.md` and `specs/a/spec.md`
- **WHEN** the changes are listed
- **THEN** its tabs are `proposal`, `specs`, `plan`, `tasks`

### Requirement: Default order of the artifact tabs

The default order is: proposal, design, implementation, tasks, other files by name, then `Specs`. Quotes around the declared schema name are not part of the name. The panel SHALL use the default order for the schema `spec-driven-impl`, for a change without a declared schema, for a schema without a readable definition, and for a name with characters other than letters, digits, `-` and `_`.

#### Scenario: Spec-driven-impl change keeps the default order

- **GIVEN** a change with `schema: spec-driven-impl`, the files `proposal.md`, `design.md`, `implementation.md`, `tasks.md` and `specs/a/spec.md`
- **AND** a definition that declares `proposal.md`, `specs/**/*.md`, `design.md`, `implementation.md`, `tasks.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `design`, `implementation`, `tasks`, `specs`

#### Scenario: Change without a declared schema uses the default order

- **GIVEN** a change without `.openspec.yaml`, with `proposal.md`, `design.md`, `tasks.md` and `specs/a/spec.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `design`, `tasks`, `specs`

#### Scenario: Schema without a definition uses the default order

- **GIVEN** a change with `schema: spec-driven`, no `schemas/spec-driven/schema.yaml`, with `proposal.md`, `tasks.md` and `specs/a/spec.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `tasks`, `specs`

#### Scenario: Schema name with a path is ignored

- **GIVEN** a change with `schema: ../outside`, the files `proposal.md` and `tasks.md`
- **AND** a file `outside/schema.yaml` in the OpenSpec directory that declares `tasks.md`, `proposal.md`
- **WHEN** the change is listed
- **THEN** its tabs are `proposal`, `tasks`

### Requirement: The active tab always belongs to the change

In a panel of a whole change, the panel SHALL show the tab that it remembers for that change. Without a remembered tab, or when the change does not have it, the panel SHALL show the first tab. The panel SHALL remember only a tab that the user chooses. `Shift+Left` and `Shift+Right` SHALL cycle the tabs in the displayed order. The panel SHALL NOT show content or an error from the read of an earlier tab or session.

#### Scenario: A change opens on its first tab

- **GIVEN** a change with the tabs `research`, `proposal`, `tasks` and no remembered tab
- **WHEN** the panel opens it
- **THEN** the `Research` tab is active and the text of `research.md` shows

#### Scenario: The first tab is not remembered

- **GIVEN** a change with the tabs `research`, `proposal`, `tasks` that the panel opened and closed without a tab choice
- **AND** the order of its tabs is now `proposal`, `research`, `tasks`
- **WHEN** the panel opens it again
- **THEN** the `Proposal` tab is active

#### Scenario: Remembered tab is kept

- **GIVEN** the panel remembers `plan` for a change with the tabs `proposal`, `specs`, `plan`, `tasks`
- **WHEN** the panel opens it
- **THEN** the `Plan` tab is active and the text of `plan.md` shows

#### Scenario: Remembered tab that the change does not have

- **GIVEN** the panel remembers `design` for a change with the tabs `proposal`, `specs`, `plan`, `tasks`
- **AND** a read of `design.md`, if the panel starts one, fails only after the text of `proposal.md` has loaded
- **WHEN** the panel opens it
- **THEN** the `Proposal` tab is active, the text of `proposal.md` shows and `File not found` does not show

#### Scenario: A late read of an earlier tab is ignored

- **GIVEN** an open change whose read of `proposal.md` is still pending
- **WHEN** the user chooses `Tasks`, `tasks.md` loads and then the read of `proposal.md` fails
- **THEN** the text of `tasks.md` shows and `File not found` does not show

#### Scenario: A change missing from the list ends the wait

- **GIVEN** a panel for the change `gone`, and a change list that succeeds without `gone`
- **WHEN** the panel opens it
- **THEN** `File not found` and `This change may have been moved or archived.` show, and `Loading...` does not show
- **AND** the same shows when the change list fails

#### Scenario: Change with only specs opens on the specs list

- **GIVEN** a change whose only tab is `specs`, with the spec `alpha`
- **WHEN** the panel opens it
- **THEN** the list shows `alpha`, no tab bar shows and `File not found` does not show

#### Scenario: Keyboard cycles in the displayed order

- **GIVEN** an open change with the tabs `proposal`, `specs`, `plan`, `tasks` and two specs
- **WHEN** the panel renders
- **THEN** the tab bar reads `Proposal`, `Specs 2`, `Plan`, `Tasks`
- **AND** `Shift+Right` from `Proposal` activates `Specs`
- **AND** `Shift+Left` from `Proposal` activates `Tasks`

### Requirement: A panel opened from a single spec shows that spec

A panel newly opened from a single spec SHALL show that spec, whatever tab is remembered for the change. A tab that the user chooses inside that panel SHALL stay with it, also when the user reopens the closed panel. Such a panel SHALL NOT change the tab remembered for the whole change. After a session switch, the panel SHALL show only the state of the new session.

#### Scenario: A chosen spec wins over the remembered tab

- **GIVEN** the panel remembers `plan` for a change with the spec `alpha`
- **WHEN** the user opens `alpha` from the change list
- **THEN** the text of the `alpha` spec shows in the `Specs` tab
- **AND** the panel of the whole change still opens on `Plan`

#### Scenario: A tab choice stays with the single-spec panel

- **GIVEN** the panel of spec `alpha`, and `plan` remembered for the whole change
- **WHEN** the user chooses `Tasks` in it, leaves that panel and returns
- **THEN** the panel of spec `alpha` shows `Tasks`
- **AND** the panel of the whole change still opens on `Plan`
- **AND** after the user closes the panel of `alpha` and reopens the closed panel, it shows `Tasks`
- **AND** after the user closes it and opens `alpha` from the change list, the `alpha` spec shows

#### Scenario: A session switch shows the new session's panel

- **GIVEN** sessions `A` and `B`, each with the panel of spec `alpha`, and `Tasks` chosen in it only in `A`
- **WHEN** the user switches from `A` to `B`
- **THEN** the text of the `alpha` spec of `B` shows, not the list of specs
