## MODIFIED Requirements

### Requirement: One-shot shortcut signals
The new-session, add-workspace and jump-to-project signals SHALL be cleared by the component that consumes them, at the moment it acts. A component that unmounts and mounts again SHALL NOT act on a signal it already consumed. A signal whose consumer cannot act yet because no workspaces are loaded SHALL NOT be cleared by that attempt. Once workspaces are loaded, a jump to an index with no workspace SHALL be cleared without acting. A press made while the sidebar is collapsed SHALL act once, at the press. A new-session press (and a project pick from the workspace picker) while the sidebar is collapsed SHALL expand the sidebar, show the name input and set the focus zone to the sidebar in the same step, so the input holds the keyboard and the app agrees. The input and its text SHALL survive a collapse and expand until the user submits or cancels.

#### Scenario: Re-expanding the sidebar does not open the folder picker
- **GIVEN** the user pressed `leader shift+w` earlier in the run and the folder picker opened
- **WHEN** the user collapses and re-expands the sidebar with `leader shift+b`
- **THEN** the workspace folder picker does not open

#### Scenario: Re-expanding the sidebar does not repeat a jump
- **GIVEN** the user jumped to a project with `Ctrl+Shift+1` and then focused the terminal
- **WHEN** the user collapses and re-expands the sidebar
- **THEN** the focus stays in the terminal

#### Scenario: A jump past the last workspace is dropped
- **GIVEN** three workspaces are loaded
- **WHEN** the user presses `Ctrl+Shift+5`, then adds two workspaces and collapses and re-expands the sidebar
- **THEN** no jump happens

#### Scenario: A press while collapsed acts once on expand
- **GIVEN** the sidebar is collapsed
- **WHEN** the user presses `leader shift+w`, then re-expands the sidebar twice
- **THEN** the folder picker opens once

#### Scenario: A new press still fires
- **GIVEN** the add-workspace signal was consumed once
- **WHEN** the user presses `leader shift+w` again
- **THEN** the folder picker opens

#### Scenario: A new-session press while collapsed expands the sidebar and focuses the input
- **GIVEN** the sidebar is collapsed and one workspace is loaded
- **WHEN** the user presses `leader shift+n`
- **THEN** the sidebar expands, the new-session name input is shown and focused, the focus zone is the sidebar, and `Escape` closes the input as in the expanded sidebar

#### Scenario: Picking a project while collapsed expands the sidebar and focuses the input
- **GIVEN** the sidebar is collapsed and two workspaces are loaded
- **WHEN** the user presses `leader shift+n` and picks a project in the picker
- **THEN** the sidebar expands, the new-session name input of that project is shown and focused, and the focus zone is the sidebar
