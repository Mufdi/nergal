## MODIFIED Requirements

### Requirement: Default read-only mode

The spec panel SHALL open every artifact in its reading view. No editor, selection popover or hover target SHALL be active until the user asks for it: annotation mode for annotations, and the editor for a direct edit, as `spec-artifact-editing` defines.

#### Scenario: Spec opens in read-only

- **WHEN** user opens any spec file in the spec panel
- **THEN** the markdown content SHALL render without an editor
- **AND** no annotation toolbar SHALL be visible
- **AND** hover, click, and text selection SHALL behave as normal browser interactions (scroll, copy)

#### Scenario: Toggle into annotation mode via button

- **WHEN** user clicks the "Annotate" button in the toolbar of the spec panel
- **THEN** the view SHALL switch to annotation mode with pinpoint targeting and selection popovers enabled
- **AND** the button SHALL show an active/pressed state

#### Scenario: Toggle into annotation mode via shortcut

- **WHEN** the spec panel has focus in the reading view and the user presses `Ctrl+Shift+H`
- **THEN** the view SHALL switch to annotation mode
- **AND** the shortcut SHALL NOT trigger any other action while the spec panel is focused

#### Scenario: Exit annotation mode

- **WHEN** user is in annotation mode and clicks the active "Annotate" button again, or presses the shortcut again
- **THEN** the view SHALL return to the reading view
- **AND** any in-progress pinpoint selection or text highlight SHALL be cleared (but stored annotations SHALL remain)
- **AND** `Escape` SHALL close only the open annotation toolbar or comment input, and the mode SHALL stay on

### Requirement: Global comment and clear-all affordances

While in annotation mode, the toolbar of the spec panel SHALL offer:

1. A "Global comment" button (and `Ctrl+Shift+O` shortcut) that opens an input for free-form feedback without an element. The entry SHALL be stored with the target `[global]`.
2. A "Clear all" button (and `Ctrl+Shift+X` shortcut) that drops all stored annotations of the artifact and shows a confirmation message.

#### Scenario: Global comment captures non-anchored feedback

- **WHEN** user opens the global comment input and submits non-empty text
- **THEN** a comment annotation SHALL be added with the target `[global]` and no position in the text
- **AND** the global input SHALL collapse

#### Scenario: Clear all wipes the current scope

- **WHEN** user clicks "Clear all" (or presses `Ctrl+Shift+X`)
- **THEN** the annotations of the artifact SHALL go from the panel and from the storage
- **AND** a message SHALL confirm "Cleared" with "All annotations removed"
