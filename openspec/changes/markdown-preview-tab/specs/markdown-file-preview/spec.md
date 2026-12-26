## ADDED Requirements

### Requirement: Source and Preview toggle

The tab of a file whose name ends in `.md` or `.markdown`, in any letter case, SHALL offer a Source view and a Preview view. It SHALL open in Source. Other file tabs SHALL NOT offer the toggle. Preview SHALL render the current text of the tab, unsaved edits included.

#### Scenario: A markdown tab opens in Source

- **GIVEN** the file `docs/a.md` with the text `# Title`
- **WHEN** the user opens it
- **THEN** the toggle shows `Source` as pressed and `Preview` as not pressed
- **AND** the editor is visible and no rendered heading exists

#### Scenario: Preview renders unsaved text

- **GIVEN** `docs/a.md` with the text `# Title`, open in Source
- **WHEN** the user changes the text to `# Changed` and selects `Preview` within 100 ms
- **THEN** a level 1 heading with the text `Changed` shows
- **AND** the editor is not visible

#### Scenario: Only markdown names get the toggle

- **GIVEN** file tabs for `README.MARKDOWN`, `src/foo.ts` and `page.mdx`
- **WHEN** each tab is active
- **THEN** only the tab of `README.MARKDOWN` shows the `Source` and `Preview` buttons

### Requirement: The toggle does not affect the editor

The editor SHALL stay in place while Preview shows. Undo history, cursor, scroll position, saving and the handling of disk changes SHALL be the same as without the toggle.

#### Scenario: Undo and cursor survive the toggle

- **GIVEN** `docs/a.md` with the text `alpha`, where the user typed ` beta` at the end
- **WHEN** the user selects `Preview`, then `Source`
- **THEN** the cursor is at position 10 and one undo gives the text `alpha`

#### Scenario: Save works while Preview shows

- **GIVEN** `docs/a.md` with unsaved text `# Draft`, shown in Preview
- **WHEN** the user presses `Ctrl+S`
- **THEN** the file is saved once with the content `# Draft`
- **AND** the view stays in Preview

#### Scenario: A disk change updates Preview

- **GIVEN** `docs/a.md` with no unsaved edits, shown in Preview with the heading `Old`
- **WHEN** the file on disk becomes `# New` and the app receives the file change notice
- **THEN** Preview shows the heading `New`

### Requirement: Disk conflicts show in Preview

The conflict notice and its actions SHALL show in Preview. Preview SHALL render the text of the tab, not the disk version, until the user resolves the conflict.

#### Scenario: A conflict is resolved from Preview

- **GIVEN** `docs/a.md` with the unsaved text `# Mine` and the disk text `# Theirs`, so a save found a conflict
- **WHEN** the user selects `Preview`
- **THEN** the notice `This file changed on disk. Autosave is paused.` shows above a heading `Mine`
- **WHEN** the user presses `Load disk version`
- **THEN** the heading is `Theirs`, the notice is gone and the keyboard focus is on the Preview

### Requirement: A line number open shows Source

Every open of a file with a line number SHALL show Source in the tab of that file. The toggle SHALL NOT change when the cursor moves: in a tab that is already on screen, a repeated open of the line it holds SHALL leave the cursor and the scroll where they are. An open without a line number SHALL keep the mode of the tab.

#### Scenario: A terminal link with a line shows Source

- **GIVEN** the tab of `docs/a.md` (5 lines), opened without a line number, in Preview
- **WHEN** the user opens `docs/a.md:3` from a terminal link
- **THEN** the tab shows Source with the cursor on line 3

#### Scenario: The same line shows Source and does not move

- **GIVEN** `docs/a.md` (5 lines) opened at line 3, then the cursor moved to line 5 and the tab, still on screen, switched to Preview
- **WHEN** the user opens `docs/a.md:3` again
- **THEN** the tab shows Source with the cursor still on line 5

#### Scenario: A dirty tab with a line shows Source

- **GIVEN** the tab of `docs/a.md` in Preview with unsaved edits
- **WHEN** the user opens `docs/a.md:3`
- **THEN** the tab shows Source and keeps the unsaved text

#### Scenario: A deep link with a line shows Source and one without keeps Preview

- **GIVEN** the tab of `docs/a.md` in Preview
- **WHEN** the same file is opened again without a line number
- **THEN** the tab stays in Preview
- **WHEN** a deep link opens that file with `line=3`
- **THEN** the tab shows Source

### Requirement: Each tab remembers its mode

A tab SHALL keep its mode while it stays open. A reopened tab SHALL start in Source.

#### Scenario: Two tabs keep their own mode

- **GIVEN** `a.md` in Preview and `b.md` in Source
- **WHEN** the user activates `b.md` and then `a.md`
- **THEN** `b.md` shows Source and `a.md` shows Preview

#### Scenario: A reopened tab starts in Source

- **GIVEN** `a.md` in Preview
- **WHEN** the user closes the tab and reopens it
- **THEN** it shows Source

### Requirement: Preview content

Preview SHALL show a leading frontmatter block as a YAML code block, whatever the block holds. Preview SHALL NOT load an image before the user clicks its placeholder. A relative link SHALL do nothing. A text longer than 262,144 characters SHALL NOT be rendered.

#### Scenario: Frontmatter shows as a code block

- **GIVEN** the text `---\ntitle: Alpha\n---\n# Body\n`
- **WHEN** Preview shows
- **THEN** a code block holds `title: Alpha`, a level 1 heading `Body` shows, and no level 2 heading exists

#### Scenario: Frontmatter cannot close its own block

- **GIVEN** the text `---\nnote: a\n~~~~~\n# Inside\n---\n# Body\n`
- **WHEN** Preview shows
- **THEN** one code block holds `~~~~~` and `# Inside`
- **AND** the only level 1 heading is `Body`

#### Scenario: Images and relative links are inert

- **GIVEN** the text `![logo](https://example.com/a.png) ![local](./b.png) [notes](./other.md)`
- **WHEN** Preview shows and the user clicks `notes`
- **THEN** no image element exists, and the buttons `[image: logo — click to load]` and `[image: local — click to load]` show
- **AND** nothing opens and the active tab does not change

#### Scenario: A large text is not rendered

- **GIVEN** a text that starts with `# Big` and has 262,145 characters
- **WHEN** Preview shows
- **THEN** it shows `This file is too large to preview (over 256 KB).` and no heading
- **AND** the same text cut to 262,144 characters renders the heading `Big`

### Requirement: Keyboard and focus

`leader shift+m` SHALL switch the mode of the active markdown tab. When the right panel is the focused zone, the keyboard focus SHALL follow to the shown view. A switch made by an agent SHALL NOT take the keyboard focus. The hidden editor SHALL NOT keep the focus.

#### Scenario: The chord switches the mode and moves the focus

- **GIVEN** `a.md` in Source, the panel zone focused and the cursor in the editor
- **WHEN** the user presses `leader shift+m`
- **THEN** Preview shows and holds the keyboard focus
- **WHEN** the user presses `leader shift+m` again
- **THEN** Source shows and the editor holds the keyboard focus

#### Scenario: An agent switch does not take the focus

- **GIVEN** `a.md` in Source and the cursor in the editor
- **WHEN** an agent runs the toggle action
- **THEN** Preview shows, the editor does not hold the focus and the Preview does not take it

#### Scenario: An agent is told whether the toggle did anything

- **GIVEN** `src/foo.ts` as the active tab
- **WHEN** an agent runs `ui.action` with `toggle-markdown-preview`
- **THEN** the result is `{id: "toggle-markdown-preview", ran: true, effect: false, reason: "the active tab is not a markdown file"}`
- **GIVEN** `a.md` in Source as the active tab
- **WHEN** an agent runs the same action
- **THEN** the result is `{id: "toggle-markdown-preview", ran: true, effect: true}` and the tab shows Preview

#### Scenario: The chord ignores other tabs and other zones

- **GIVEN** `src/foo.ts` as the active tab
- **WHEN** the user presses `leader shift+m`
- **THEN** no tab changes
- **GIVEN** `a.md` as the active tab and the focus in the terminal
- **WHEN** the user presses `leader shift+m`
- **THEN** Preview shows and the focus stays in the terminal
