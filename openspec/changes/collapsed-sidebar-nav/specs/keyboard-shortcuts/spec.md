## MODIFIED Requirements

### Requirement: One-shot shortcut signals
The new-session, add-workspace and jump-to-project signals SHALL be cleared by the component that consumes them, at the moment it acts. A component that unmounts and mounts again SHALL NOT act on a signal it already consumed. A signal whose consumer cannot act yet because no workspaces are loaded SHALL NOT be cleared by that attempt. Once workspaces are loaded, a jump to an index with no workspace SHALL be cleared without acting. A press made while the sidebar is collapsed SHALL act once. The add-workspace and jump-to-project signals act at the press. The new-session signal shows its name input when the sidebar expands, and the input and its text SHALL survive a collapse and expand until the user submits or cancels.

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

#### Scenario: A new-session press while collapsed shows the input once on expand
- **GIVEN** the sidebar is collapsed and one workspace is loaded
- **WHEN** the user presses `leader shift+n`, then expands the sidebar
- **THEN** the new-session name input appears once, and `Escape` closes it as in the expanded sidebar
