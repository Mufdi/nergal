# claude-artifacts-panel Specification

## Purpose

TBD - created by archiving change artifacts-panel. Update Purpose after archive.

## Requirements

### Requirement: The panel lists the publishes of the current conversation

The Artifacts panel SHALL list each artifact that the current Claude Code conversation of the active session published. Subagents, the conversations it continues and the conversations that continue it are included. Both publishing routes count: the built-in artifact tool and the `claude-artifacts` server. Each entry SHALL show title, version and publish time, newest first. Only the newest publish of one artifact SHALL appear; two publishes with one identifier or one accepted link are one artifact. Reads and failed publishes SHALL add nothing. A change of the session's stored conversation identifier SHALL reload the list and close the preview, also for a move to a continuation; a restart with the same identifier SHALL keep it. A conversation without a transcript file has no publishes. A reload SHALL keep the selected entry.

#### Scenario: Publishes of both routes appear newest first

- **GIVEN** the built-in tool published artifact `a1`, title `Report`, revision 1, at `2026-12-01T10:00:00Z`
- **AND** the server published artifact `b2`, title `Dash`, revision 3, at `2026-12-01T11:00:00Z`
- **WHEN** the panel loads
- **THEN** it lists `Dash` with version `v3`, then `Report` with version `v1`

#### Scenario: A newer publish replaces the older one

- **GIVEN** artifact `a1` was published as `Report`, revision 1, at `10:00:00Z`, then as `Report final`, revision 2, at `12:00:00Z`
- **WHEN** the panel loads
- **THEN** it lists one entry: `Report final`, `v2`, `12:00:00Z`

#### Scenario: One artifact published by both routes appears once

- **GIVEN** the built-in tool published `a1` and then the server published `z9`, both with link `https://claude.ai/code/artifact/x1`
- **WHEN** the panel loads
- **THEN** it lists one entry, the one of the server publish
- **AND** two publishes with different identifiers and no link stay two entries

#### Scenario: A continued conversation keeps the earlier publishes

- **GIVEN** conversation `c1` holds publish `a1` and a subagent publish `a2`, and continued into `c2`, which holds publish `b1`
- **WHEN** the panel loads for `c2`
- **THEN** it lists `a1`, `a2` and `b1`
- **AND** with a `c2` that holds no turn, it lists `a1` and `a2`
- **AND** with `c1` as the stored conversation, it lists `a1`, `a2` and `b1`

#### Scenario: A conversation without a transcript file

- **GIVEN** the session stores conversation `c9` and no transcript file of `c9` exists
- **WHEN** the list is requested
- **THEN** it holds no entry and the request succeeds
- **AND** with a transcript file of `c9` that cannot be read, the request fails

#### Scenario: A subagent publish is listed

- **GIVEN** the only publish of the conversation, title `Child page`, was made by a subagent
- **WHEN** the panel loads
- **THEN** it lists one entry titled `Child page`

#### Scenario: Reads and failed publishes add nothing

- **GIVEN** the conversation holds one artifact read and one publish that ended in an error
- **WHEN** the panel loads
- **THEN** it lists no entry

#### Scenario: A conversation without publishes

- **GIVEN** a Claude Code session whose conversation published nothing
- **WHEN** the panel loads
- **THEN** it shows `No artifacts published in this conversation.`

#### Scenario: A Codex session

- **GIVEN** the active session runs Codex
- **WHEN** the user opens the panel
- **THEN** it shows `Artifacts come from Claude Code sessions.` and reads no transcript

#### Scenario: A new conversation replaces the list

- **GIVEN** the panel previews an entry of conversation `c1`, and a list request is still unanswered
- **WHEN** the session starts conversation `c2` without publishes, and the old request answers after the new one
- **THEN** the preview closes
- **AND** the panel shows `No artifacts published in this conversation.`

#### Scenario: A session start of the same conversation keeps the preview

- **GIVEN** the panel previews an entry of conversation `c1`
- **WHEN** a session start arrives and the list still names conversation `c1`
- **THEN** the preview stays open with the same page

#### Scenario: A reload keeps the selected entry

- **GIVEN** the list holds `A` and `B`, and `B` is selected
- **WHEN** a reload adds the newer `C` above them and the user presses `O`
- **THEN** `B` is still selected and the browser receives the link of `B`

#### Scenario: The list reloads when a turn ends

- **GIVEN** the panel shows session `s1` with no entry, and then the conversation gains one publish
- **WHEN** a turn of `s1` ends
- **THEN** the panel lists one entry
- **AND** a turn end of session `s2` causes no reload

### Requirement: Only claude.ai links can be opened

An entry SHALL offer "Open" only for a link with scheme `https`, host `claude.ai`, no user info and no port but the default one. "Open" SHALL send that link to the external browser.

#### Scenario: Foreign links are dropped

- **GIVEN** publishes with the links `https://claude.ai/code/artifact/x1`, `https://claude.ai.evil.example/a`, `http://claude.ai/a`, `https://u@claude.ai/a`, `https://claude.ai:8443/a` and `javascript:alert(1)`
- **WHEN** the panel loads
- **THEN** only the first entry has a link

#### Scenario: Open sends the link to the external browser

- **GIVEN** an entry with link `https://claude.ai/code/artifact/x1` and an entry without a link
- **WHEN** the user clicks "Open" on the first entry
- **THEN** the external browser receives `https://claude.ai/code/artifact/x1` once
- **AND** the second entry has no "Open" button

### Requirement: A local page is offered for preview

An entry SHALL offer a preview only when its page is a local regular file, with extension `.html` or `.htm`, of at most 16 MiB (16777216 bytes). Any other entry SHALL offer only its link. A later publish that changes the page without naming a local file SHALL remove the preview. The local path MUST be absolute. A secondary page SHALL NOT replace the entry page of an artifact, whichever route sent it. A preview request SHALL name a listed artifact, never a path. A failed read SHALL show a message that differs from the empty list, and the user SHALL be able to return to the list. A reply to a closed preview SHALL change nothing.

#### Scenario: Preview availability follows the local file

- **GIVEN** five publishes whose pages are an existing 20-byte `.html` file, a deleted `.html` file, an existing `.json` file, a `.html` file of 16777217 bytes and the relative path `out/index.html`
- **WHEN** the panel loads
- **THEN** only the first entry offers a preview

#### Scenario: An edit without a local file drops the preview

- **GIVEN** artifact `b2` was published from local `index.html`
- **WHEN** a later edit of `b2` names no local file
- **THEN** `b2` offers no preview
- **AND** a later file publish of artifact `c3` that names only `style.css` keeps the preview of `c3`

#### Scenario: A second page does not replace the entry page

- **GIVEN** artifact `c3` was published from local `index.html`
- **WHEN** a later file publish of `c3` names only `about.html`
- **THEN** the preview of `c3` shows the content of `index.html`

#### Scenario: A part sent by the built-in tool is not the page

- **GIVEN** the built-in tool published artifact `d4` in parts, and the last result serves only `cards/one.html` from a local file
- **WHEN** the panel loads
- **THEN** `d4` offers no preview
- **AND** an artifact `e5` whose result serves only `index.html`, followed by a result that serves only `about.html`, previews the content of `index.html`

#### Scenario: A failed read shows a message

- **GIVEN** an entry offered a preview and its file was then deleted
- **WHEN** the user presses `Enter` on it, then `Escape`
- **THEN** the panel shows `Could not read this page.`, then the list again
- **AND** a list request that fails shows `Could not read the artifacts.`

#### Scenario: A preview reply after Escape is ignored

- **GIVEN** the user pressed `Enter` on an entry and the page is not yet read
- **WHEN** the user presses `Escape`, and then the page arrives, or the read fails
- **THEN** the panel still shows the list, without a message

#### Scenario: A preview of an unlisted artifact is refused

- **GIVEN** the conversation published only artifact `a1`
- **WHEN** a preview of artifact `zz` is requested
- **THEN** the request fails with `artifact not found` and no file is read

### Requirement: The preview runs no script and loads nothing remote

The preview SHALL show the page without any permission: no scripts, forms, popups or same origin. The page SHALL get only its inline styles and `data:` images. Fonts and media do not load. The page SHALL fill the preview area without border or margin, on a white background when it sets none. A click inside the page SHALL NOT load another document, whatever markup the page holds.

#### Scenario: Active content is neutralised

- **GIVEN** a page holding a script, a `template shadowrootmode="open"` with a link to `https://evil.example`, and the text `"></iframe><a href="https://evil.example">`
- **WHEN** the user previews it
- **THEN** the panel frame has an empty sandbox and its body holds only one inner frame with an empty sandbox
- **AND** the outer styles give the body no margin and the inner frame the full width and height, no border and a white background
- **AND** the policy around the inner frame is `default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src 'none'`
- **AND** the inner frame receives the page text unchanged

### Requirement: A page that multiplies its drawing is refused

A page SHALL NOT be drawn when its SVG references add up to more than 20,000 elements, counting what a reference draws through other references. A page with an SVG image that holds a reference SHALL be refused too. The panel SHALL show "This page is too heavy to preview." and keep the link and the way back.

#### Scenario: A page that multiplies its drawing is not previewed

- **GIVEN** entry `A`, whose page has nine SVG groups and each one draws the previous group ten times
- **WHEN** the user previews `A`
- **THEN** no page is drawn and the panel shows "This page is too heavy to preview."; `Escape` returns to the list

### Requirement: The panel is reachable and keyboard driven

The top bar and the command palette SHALL open the panel. The panel SHALL move with `ArrowUp` and `ArrowDown`, preview with `Enter`, return with `Escape` and open the link with `O`. It SHALL take keyboard focus only when the user opened it. The keys SHALL keep working after the mouse used the preview.

#### Scenario: Top bar and palette reach the panel

- **GIVEN** a session with every optional panel disabled
- **WHEN** the top bar renders and the user runs "Open Artifacts Panel" from the palette
- **THEN** the top bar lists an "Artifacts" button
- **AND** the right panel shows the Artifacts view

#### Scenario: Enter previews after the mouse opened a link

- **GIVEN** the panel lists `A` and `B`, both with link and preview, and the user clicked "Open" on `A`
- **WHEN** the user presses `ArrowDown` and `Enter`
- **THEN** the page of `B` is previewed and the browser received only the link of `A`, once

#### Scenario: Keyboard moves, previews and opens

- **GIVEN** the panel lists two entries with link and preview, and the first is selected
- **WHEN** the user presses `ArrowDown`, `Enter`, `Escape`, then `O`
- **THEN** the second page is previewed, the list returns with the second entry selected, and the browser receives the second link

#### Scenario: Leaving the preview with the mouse keeps the keys

- **GIVEN** the preview frame holds keyboard focus
- **WHEN** the mouse leaves the frame and the user presses `Escape`
- **THEN** focus is on the panel and the list returns

#### Scenario: An agent opens the panel without taking focus

- **GIVEN** the terminal has keyboard focus
- **WHEN** an agent runs "Open Artifacts Panel"
- **THEN** the panel shows and the focused element is unchanged
