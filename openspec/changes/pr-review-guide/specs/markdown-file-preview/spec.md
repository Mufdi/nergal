## MODIFIED Requirements

### Requirement: Preview limits and failures

A text longer than 262,144 characters SHALL NOT be rendered. A text SHALL NOT be rendered either when its render cost is over 2,500,000,000: for each run of lines without a blank line, outside fenced code blocks, the square of the number of characters from the first `[` of the run to its end, summed. The same SHALL hold for a text whose estimated render time is over 4 seconds, from the marks that are read again and again: emphasis, brackets, table cells, open comments, lines after a quote or list, nested lists. The preview then shows a notice that names the reason. When a text cannot be rendered, or nests quotes, lists or footnotes more than 100 levels deep, the preview SHALL show `This file could not be previewed.` and the rest of the app SHALL keep working.

#### Scenario: A large text is not rendered

- **GIVEN** a text that starts with `# Big` and has 262,145 characters
- **WHEN** Preview shows
- **THEN** it shows `This file is too large to preview (over 256 KB).` and no heading
- **AND** the same text cut to 262,144 characters renders the heading `Big`

#### Scenario: A long run without a blank line is not rendered

- **GIVEN** a heading `# Log`, a blank line, the line `range [0, 100) accepted` and log lines without a blank line up to 60,000 characters
- **WHEN** Preview shows
- **THEN** it shows `This file would take too long to preview.` and no heading

#### Scenario: Several runs add up

- **GIVEN** five such runs of 25,000 characters separated by blank lines
- **WHEN** Preview shows
- **THEN** it shows the same notice

#### Scenario: A long run without an open bracket is rendered

- **GIVEN** `# Log`, a blank line and 1,000 log lines without `[` and without a blank line
- **WHEN** Preview shows
- **THEN** the heading `Log` shows

#### Scenario: A long README and a changelog are rendered

- **GIVEN** a README with 200 short sections with links and lists, and a changelog with 60 releases of 20 entries each, separated by blank lines
- **WHEN** Preview shows each one
- **THEN** its level 1 heading shows

#### Scenario: A big fenced log is rendered

- **GIVEN** a log of 120,000 characters that holds `[` inside a fence of three backticks, and the same inside a fence of four tildes
- **WHEN** Preview shows
- **THEN** the heading above the fence shows and no notice shows

#### Scenario: A render error shows a notice and Source still works

- **GIVEN** a line of 20,000 `>` characters followed by `deep`
- **WHEN** Preview shows
- **THEN** it shows `This file could not be previewed.`
- **WHEN** the user selects `Source`
- **THEN** the editor is visible and the notice is gone

#### Scenario: A small text that would block the window is not rendered

- **GIVEN** in turn a table of 2,000 columns with 1,000 rows of one cell, and `a**b*` repeated to 32,000 characters
- **WHEN** Preview shows
- **THEN** it shows `This file would take too long to preview.`

#### Scenario: Ordinary large documents are rendered

- **GIVEN** in turn a README of 262,144 characters with short sections, lists, code and tables, and a table of 300 rows and 4 columns
- **WHEN** Preview shows
- **THEN** each one shows without a notice
