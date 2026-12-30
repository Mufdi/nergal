## MODIFIED Requirements

### Requirement: The PR viewer lists its keys

The PR viewer hint bar SHALL list `j/k` (hunks), `a` (annotate the hunk), `g` (the other view), `v` (in the Diff view, mark the file as viewed; in the Guide view, mark the open section as reviewed, while a guide shows), `c` (copy the active chunk), `Shift+C` (copy the file, or the section in the Guide view), `u` (update the guide, only while it is for an earlier version), `Ctrl+←/→` (files in the Diff view, sections in the Guide view), `Ctrl+Shift+K` (file picker) and `M` (merge). It SHALL hide `a` in the Guide view, `j/k`, `a` and `c` when the view shows no hunks, `Ctrl+Shift+K` when the PR has no files, and `M` when the PR is not open or an annotation draft is open. The Conflicts hint bar SHALL list `Ctrl+Shift+K` (file picker) whenever there are conflicted files, even before a file shows regions. A hint beside a single control in the git panel (a pane header or a field label) MAY stay inline and SHALL use 10px text.

#### Scenario: PR viewer shows its keys
- **GIVEN** the PR viewer shows an open PR with at least one hunk
- **THEN** its hint bar shows chips for `j`/`k`, `a`, `Ctrl+←`/`Ctrl+→` and `M` with their labels

#### Scenario: The hint bar follows the view
- **GIVEN** the PR viewer shows open PR #12 with 3 hunks and a guide
- **WHEN** the Diff view shows, and then the user presses `g`
- **THEN** the Diff view lists `v` with the label `viewed`, `g` with the label `guide` and `Ctrl+←`/`Ctrl+→` with the label `file`
- **AND** the Guide view lists `j`/`k`, `g` with the label `diff` and `Ctrl+←`/`Ctrl+→` with the label `section` and `v` with the label `reviewed`, and does not list `a`
