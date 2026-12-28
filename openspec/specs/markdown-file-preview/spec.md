# markdown-file-preview Specification

## Purpose

TBD - created by archiving change markdown-preview-tab. Update Purpose after archive.

## Requirements

### Requirement: Source and Preview toggle

The tab of a file whose name ends in `.md` or `.markdown`, in any letter case, SHALL offer a Source view and a Preview view. It SHALL open in Source, and Source SHALL highlight markdown. Other file tabs SHALL NOT offer the toggle. Preview SHALL render the current text of the tab, unsaved edits included.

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

#### Scenario: A .markdown file has markdown highlighting

- **GIVEN** `docs/x.markdown` with the text `# Title`
- **WHEN** the user opens it
- **THEN** the heading is highlighted in Source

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

Every open of a file with a line number SHALL show Source in the tab of that file. When such an open leaves Preview and the right panel is the focused zone, the keyboard focus SHALL go to the editor, unless an agent made the open. The toggle SHALL NOT change when the cursor moves: in a tab that is already on screen, a repeated open of the line it holds SHALL leave the cursor and the scroll where they are. An open without a line number SHALL keep the mode of the tab.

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

#### Scenario: A line open that leaves Preview focuses the editor

- **GIVEN** `docs/a.md` (5 lines) opened at line 3, then switched to Preview with the keyboard focus on the Preview
- **WHEN** the user opens `docs/a.md:3` again
- **THEN** Source shows and the editor holds the keyboard focus

#### Scenario: An agent line open does not take the focus

- **GIVEN** the same tab in Preview and the keyboard focus in the terminal
- **WHEN** an agent opens `docs/a.md:3`
- **THEN** Source shows and the focus stays in the terminal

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

Preview SHALL show a leading frontmatter block as a YAML code block, whatever the block holds, also after a byte order mark or with spaces or tabs after a delimiter. Preview SHALL NOT load an image before the user clicks its placeholder, and a click on the placeholder of an image inside a link SHALL only load the image. A relative link SHALL do nothing.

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

#### Scenario: Frontmatter with a BOM or trailing spaces shows as a code block

- **GIVEN** a frontmatter block with `title: A` after a byte order mark, and one whose delimiters end in spaces and a tab, each followed by `# B`
- **WHEN** Preview shows
- **THEN** the only level 1 heading is `B` and no level 2 heading exists

#### Scenario: Loading an image does not open its link

- **GIVEN** `[![CI](https://img.example/b.png)](https://example.com/x)`, and the same image inside a link to `obsidian://open?vault=V`
- **WHEN** the user clicks the placeholder `[image: CI — click to load]`
- **THEN** the image `CI` shows and nothing opens

### Requirement: Markdown blocks

A code block SHALL keep its line breaks, with or without a language, and inline code SHALL stay inline. A list that holds a task item SHALL keep its bullets on the other items, and headings of every level SHALL look like headings.

#### Scenario: A code block keeps its lines

- **GIVEN** the lines `src/`, `  components/` and `    editor/` in a bare fence, in an indented block and in a `text` fence
- **WHEN** the text is shown in Preview or in the view with annotations
- **THEN** one block holds the three lines with their breaks and indentation

#### Scenario: Inline code stays inline

- **GIVEN** the text ``run `pnpm test` now``
- **WHEN** the text is shown
- **THEN** `pnpm test` stays inside its paragraph and no block exists

#### Scenario: A code block without a language can be annotated

- **GIVEN** a bare fence in the view with annotations, in annotation mode
- **WHEN** the user clicks the code
- **THEN** the block is highlighted and the annotation toolbar shows

#### Scenario: Deep headings are styled

- **GIVEN** `#### Four`, `##### Five` and `###### Six`
- **WHEN** the text is shown
- **THEN** each one is a bold heading

#### Scenario: A list with a task item keeps its bullets

- **GIVEN** the list `- plain` and `- [ ] task`
- **WHEN** the text is shown
- **THEN** the plain item has a bullet and the task item shows its checkbox instead

### Requirement: Preview limits and failures

A text longer than 262,144 characters SHALL NOT be rendered. A text SHALL NOT be rendered either when its render cost is over 2,500,000,000: for each run of lines without a blank line, outside fenced code blocks, the square of the number of characters from the first `[` of the run to its end, summed. The preview then shows a notice that names the reason. When a text cannot be rendered, the preview SHALL show `This file could not be previewed.` and the rest of the app SHALL keep working.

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
