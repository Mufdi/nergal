# spec-annotations Specification

## Purpose
TBD - created by archiving change spec-annotation-mode. Update Purpose after archive.

## Requirements

### Requirement: Default read-only mode

The `SpecPanel` SHALL open every active spec file in read-only mode by default. No inline editing, text selection popovers, or pinpoint hover targeting SHALL be active until the user explicitly enables annotation mode.

#### Scenario: Spec opens in read-only

- **WHEN** user opens any spec file in the spec panel
- **THEN** the markdown content SHALL render without editable affordances
- **AND** no annotation toolbar SHALL be visible
- **AND** hover, click, and text selection SHALL behave as normal browser interactions (scroll, copy)

#### Scenario: Toggle into annotation mode via button

- **WHEN** user clicks the "Annotate" button in the `SpecPanel` toolbar
- **THEN** the view SHALL switch to annotation mode with pinpoint targeting and selection popovers enabled
- **AND** the button SHALL show an active/pressed state

#### Scenario: Toggle into annotation mode via shortcut

- **WHEN** the `SpecPanel` has focus and the user presses `Ctrl+Shift+H`
- **THEN** the view SHALL switch to annotation mode
- **AND** the shortcut SHALL NOT trigger any other action while the `SpecPanel` is focused

#### Scenario: Exit annotation mode

- **WHEN** user is in annotation mode and clicks the active "Annotate" button again, presses the shortcut again, or presses Escape with no active selection
- **THEN** the view SHALL return to read-only mode
- **AND** any in-progress pinpoint selection or text highlight SHALL be cleared (but stored annotations SHALL remain)

### Requirement: Annotation targeting and types reuse plan-annotations behavior

While in annotation mode, the `SpecPanel` SHALL use the same `AnnotatableMarkdownView` component and annotation types (Comment, Replace, Delete, Insert) defined by the `plan-annotations` capability, with identical hover targeting, selection popovers, and gutter markers.

#### Scenario: Pinpoint hover highlights elements

- **WHEN** annotation mode is active and user hovers over a paragraph, heading, list item, table cell, or code block
- **THEN** the element SHALL display the same dashed outline and tooltip used in plan annotations

#### Scenario: All four annotation types available

- **WHEN** user clicks a pinpointed element
- **THEN** the floating toolbar SHALL offer Comment, Replace, Delete, and Insert actions with identical semantics to plan annotations

#### Scenario: Text selection creates annotation

- **WHEN** user selects text within the spec content and releases the mouse
- **THEN** the selected text SHALL persist as a `<mark>` and a popover with Comment and Replace SHALL appear

### Requirement: Annotation scope is discriminated, not string-keyed

The annotation store SHALL discriminate plan vs spec scope via an `AnnotationScope` tagged union (`{ kind: "plan"; sessionId } | { kind: "spec"; specPath }`) and SHALL hold per-scope buffers in separate atoms (`annotationMapAtom` for plans keyed by `sessionId`, `specAnnotationMapAtom` for specs keyed by `specPath`). This guarantees compile-time isolation between plan and spec annotations without a composite string identifier.

#### Scenario: Annotations isolated per spec file

- **WHEN** user adds annotations on spec A and then opens spec B
- **THEN** spec B SHALL display zero annotations
- **WHEN** user reopens spec A
- **THEN** spec A SHALL display its original annotations intact

#### Scenario: Plan and spec annotations do not collide

- **WHEN** the active session has plan annotations pending AND the user adds spec annotations
- **THEN** both sets SHALL remain independently visible in their respective panels
- **AND** neither SHALL contaminate the other's count or serialization
- **AND** the plan delivery path (plan-review FIFO) and the spec delivery path (`UserPromptSubmit` hook) SHALL operate independently

### Requirement: Spec annotations persist to SQLite for the duration of the change

Spec annotations SHALL be persisted to SQLite via the Tauri commands `save_spec_annotation`, `get_spec_annotations(spec_key)`, `delete_spec_annotation(id)`, `clear_spec_annotations(spec_key)`, and `count_spec_annotations_by_prefix(like_pattern)`. Persistence SHALL be keyed by `spec_key` (the spec's repo-relative artifact path) so annotations survive panel closes, tab switches, and app restarts while the change is still active.

This requirement supersedes the MVP "in-memory only" intent in the original proposal — persistence proved necessary because users edit specs across sessions and lose context when annotations evaporate.

#### Scenario: Annotations survive panel close

- **WHEN** user creates annotations on a spec and closes the spec panel
- **THEN** the next reopen of that spec SHALL repopulate the annotations from SQLite
- **AND** annotation counts in artifact tabs SHALL reflect the persisted state

#### Scenario: Counts aggregated across a change

- **WHEN** a change contains multiple spec artifacts and several have annotations
- **THEN** `count_spec_annotations_by_prefix(<change-prefix>)` SHALL return the aggregate count
- **AND** the artifact tab bar SHALL display per-artifact counts using the same source of truth

### Requirement: Send annotations to Claude via chat injection

The `SpecPanel` SHALL provide a "Send to Agent" action in the annotation toolbar that serializes all annotations for the currently viewed spec (or other artifact) and queues them into `HookState.pending_annotations` via the `set_pending_annotations` Tauri command. The serialized payload SHALL include the artifact's repo-relative path so Claude can read the file directly. Delivery SHALL happen via the existing `inject-edits` (`UserPromptSubmit`) hook — NOT via the plan-review FIFO.

#### Scenario: Send to Claude queues feedback

- **WHEN** user has one or more annotations on a spec and clicks "Send to Agent" (or presses `Ctrl+Shift+R`)
- **THEN** the system SHALL call `serializeSpecAnnotations(annotations, { changeName, artifactPath, isMaster })`
- **AND** the serialized result SHALL be passed to `set_pending_annotations`
- **AND** the local annotations for that scope SHALL be cleared (in-memory atom + SQLite for that `spec_key`)
- **AND** annotation mode SHALL exit
- **AND** a toast SHALL confirm "Feedback queued — Will be sent in your next prompt"

#### Scenario: Master spec vs change-scoped spec context

- **WHEN** the spec being annotated is under `openspec/specs/<capability>/spec.md` (master spec)
- **THEN** the serialized payload header SHALL read `Review the OpenSpec capability spec and address my annotations.`
- **AND** the `Change:` field SHALL read `(master specs)`
- **AND** the `File:` field SHALL contain the master-spec path
- **WHEN** the spec being annotated is under `openspec/changes/<change>/...`
- **THEN** the header SHALL read `Review the OpenSpec change artifact and address my annotations.`
- **AND** the `Change:` field SHALL contain the change slug
- **AND** the `File:` field SHALL contain the change-scoped path

#### Scenario: Next user prompt injects feedback

- **WHEN** the user sends their next message in the active session after queuing spec feedback
- **THEN** the `inject-edits` hook SHALL read `pending_annotations` and append the serialized feedback to the prompt submitted to Claude
- **AND** `pending_annotations` SHALL be cleared after injection

### Requirement: Global comment and clear-all affordances

While in annotation mode, the `SpecPanel` toolbar SHALL expose:

1. A "Global comment" button (and `Ctrl+Shift+O` shortcut) that opens an input for free-form feedback NOT anchored to a specific element. Submitted entries SHALL be stored with `target: "[global]"`.
2. A "Clear all" button (and `Ctrl+Shift+X` shortcut) that drops all annotations for the current scope (in-memory + SQLite for that `spec_key`) and shows a toast confirmation.

These are post-MVP additions discovered during implementation; they replace the original "explicit Edit directly escape hatch" requirement (which was deferred indefinitely — direct file editing happens in the user's external editor, not in nergal's spec panel).

#### Scenario: Global comment captures non-anchored feedback

- **WHEN** user opens the global comment input and submits non-empty text
- **THEN** an annotation of type `comment` SHALL be added with `target: "[global]"` and empty DOM metas
- **AND** the global input SHALL collapse

#### Scenario: Clear all wipes the current scope

- **WHEN** user clicks "Clear all" (or presses `Ctrl+Shift+X`)
- **THEN** the local atom for the active scope SHALL be emptied
- **AND** the persisted SQLite rows for that `spec_key` SHALL be deleted
- **AND** a toast SHALL confirm "Cleared — All annotations removed"

### Requirement: Multi-artifact navigation with per-artifact counts

When a change exposes multiple artifacts (proposal, design, tasks, specs), the `SpecPanel` SHALL render an artifact tab bar at the top of the panel. Each tab SHALL display:

- The artifact's icon + label.
- For `specs` tabs: the count of spec files in the change.
- For any artifact with annotations: a count badge.

The active artifact SHALL be visually distinguished and switching artifacts SHALL preserve the scroll position-aware annotation state of the previously active artifact (annotations remain on each artifact independently).

#### Scenario: Annotation counts per artifact tab

- **WHEN** a change has annotations on proposal.md and on a spec file
- **THEN** the proposal tab SHALL render its count badge
- **AND** the specs tab SHALL render its aggregate count badge (summed across all spec files in the change)
- **AND** counts SHALL update reactively when annotations are added or removed

### Requirement: OpenSpec directory is configurable per workspace

Each workspace SHALL resolve its OpenSpec directory via an optional override (`workspace_config.openspec_dir`, migration `012`), defaulting to `<repo>/openspec` when unset. The override lets specs live outside the code repo so the repo stays clean. All read/write/list/search/open-in-editor paths SHALL resolve through this override; settings SHALL expose it under the Paths section, prefilled with the computed default.

#### Scenario: Override redirects spec resolution

- **WHEN** a workspace has `openspec_dir` set to a directory outside the repo
- **THEN** `list_openspec_changes`, `read_openspec_artifact`, `write_openspec_artifact`, search, and open-in-editor SHALL resolve against that directory
- **AND** clearing the override (empty value) SHALL revert to `<repo>/openspec`

#### Scenario: Settings field prefills the default

- **WHEN** the user opens Settings → Paths for a workspace with no override
- **THEN** the OpenSpec Directory field SHALL show the computed default `<repo>/openspec`
- **AND** applying a value equal to the default SHALL store no override (NULL)

#### Scenario: Watcher follows the resolved openspec dir

- **WHEN** the active session changes (or its override is saved)
- **THEN** the frontend SHALL call `watch_openspec_for_session`, re-targeting the file watcher at that session's resolved openspec dir
- **AND** `openspec:changed` SHALL fire for edits made under an override that lives outside the repo

#### Scenario: Path field validates live and saves with Settings

- **WHEN** the user edits the OpenSpec Directory field
- **THEN** it SHALL validate case-insensitively (like Obsidian paths) without a per-field Apply button
- **AND** the value SHALL persist on the global Settings Save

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
