## ADDED Requirements

### Requirement: A session keeps what its conversations published

The system SHALL remember each conversation identifier that a Claude Code session stored. For each one it SHALL remember the publishes: title, version, publish time, accepted link and local page path. It SHALL record them when the panel lists the session, when the session leaves a conversation and when a conversation ends. A remembered publish SHALL stay after its transcript is gone. A later publish by a left conversation, its subagents or its continuations SHALL be recorded at the next list. A transcript that could not be read SHALL be read again at a later list. Deleting the session, or its workspace, SHALL remove the memory. A session of another agent SHALL record nothing. An upgrade SHALL keep every stored session unchanged and SHALL start with an empty memory.

#### Scenario: A new conversation keeps the earlier publishes

- **GIVEN** session `s1` stores conversation `c1`, which published `a1`, title `Report`, and the panel listed it
- **WHEN** `s1` starts conversation `c2`, which published nothing, and the list is requested
- **THEN** the list holds one entry, `Report`, marked as earlier

#### Scenario: A deleted transcript keeps its remembered publishes

- **GIVEN** the list of `s1` held `a1`, title `Report`, revision 1, link `https://claude.ai/code/artifact/x1`, from `c1`, and `s1` then started `c2`
- **WHEN** the transcript of `c1` is deleted and the list is requested
- **THEN** it holds one earlier entry: `Report`, `v1`, link `https://claude.ai/code/artifact/x1`

#### Scenario: A later publish of a left conversation is recorded

- **GIVEN** `c1` continued into `c1b`, the list recorded `a1` of `c1`, and `s1` stores `c2`
- **WHEN** a subagent of `c1` publishes `a2`, `c1b` publishes `a3`, and the list is requested
- **THEN** it holds `a1`, `a2` and `a3`, each marked as earlier
- **AND** after the transcript of `c1` is deleted and `c1b` publishes `a4`, the list also holds `a4`

#### Scenario: An unreadable subagent transcript is read again

- **GIVEN** `s1` stores `c2`, and `c1` published `a1` and has a subagent transcript with publish `a2` that cannot be read
- **WHEN** the list is requested, the subagent transcript becomes readable, and the list is requested again
- **THEN** the first list holds only `a1` and the second holds `a1` and `a2`

#### Scenario: A conversation is recorded when the session leaves it

- **GIVEN** `s1` stores `c1`, which published `a1`, and the panel never listed `s1`
- **WHEN** `s1` starts `c2`, then the transcript of `c1` is deleted, then the list is requested
- **THEN** it holds one earlier entry, `a1`

#### Scenario: A conversation is recorded when it ends

- **GIVEN** `s1` stores `c1`, which published `a1`, and the panel never listed `s1`
- **WHEN** `c1` ends, then its transcript is deleted, then the list is requested
- **THEN** it holds one entry, `a1`, marked as earlier

#### Scenario: A nested headless run is not a conversation of the session

- **GIVEN** a Claude Code session in conversation `c1`, where the agent runs a headless Claude Code process with conversation `n1` that publishes one artifact
- **WHEN** `n1` ends and the list is requested
- **THEN** the artifact of `n1` is not listed and the session does not remember `n1`

#### Scenario: Deleting removes the memory

- **GIVEN** sessions `s1` and `s2` of one workspace each remember conversation `c1` and publish `a1`
- **WHEN** `s1` is deleted
- **THEN** nothing of `s1` stays stored, and `s2` still lists `a1`
- **AND** after the workspace is deleted, nothing of `s2` stays stored

#### Scenario: A Codex session records nothing

- **GIVEN** a Codex session `x1`
- **WHEN** it starts thread `t1`, ends it, and its list is requested
- **THEN** nothing is stored for `x1` and the list holds no entry

#### Scenario: The upgrade keeps every session

- **GIVEN** a database from before this change with session `s1`, which stores conversation `c1`
- **WHEN** the new version opens it
- **THEN** `s1` still stores `c1` and no publish is remembered
- **AND** the first list of `s1` records the publishes of `c1`

### Requirement: The panel separates this conversation from earlier ones

The list SHALL hold the publishes of the current conversation first, then the remembered publishes that the current conversation does not have. Each group SHALL be newest first. One artifact SHALL appear once, in the first group when the current conversation published it, with the values of its newest publish. A later publish that names no page SHALL follow the existing preview rules across conversations. When an earlier entry exists, the panel SHALL show the headings `This conversation` and `Earlier in this session`. Arrow keys, `Enter` and `O` SHALL treat both groups as one list. An earlier transcript that cannot be read SHALL NOT fail the list.

#### Scenario: Earlier publishes appear below the current ones

- **GIVEN** `c1` published `a1`, title `Report`, at `2026-12-01T10:00:00Z`, and `c2` published `b2`, title `Dash`, at `11:00:00Z`
- **WHEN** `s1` stores `c2` and the panel loads
- **THEN** it shows `This conversation`, `Dash`, `Earlier in this session`, `Report`, in this order

#### Scenario: An artifact published again appears once

- **GIVEN** `c1` published `a1` as `Report`, revision 1, and `c2` published `a1` as `Report final`, revision 2, both with link `https://claude.ai/code/artifact/x1`
- **WHEN** `s1` stores `c2` and the list is requested
- **THEN** it holds one entry, `Report final`, `v2`, not marked as earlier

#### Scenario: A later conversation keeps or drops the page

- **GIVEN** `c1` published `b2` and `c3` from local `index.html` files
- **WHEN** `c2` publishes `b2` with only `style.css`, and edits `c3` without a local file
- **THEN** `b2` offers a preview and `c3` offers none

#### Scenario: A resumed conversation does not bring back an old page

- **GIVEN** `c1` published `a1` from a local `index.html` at `10:00:00Z`, and `c2` edited `a1` without a local file at `11:00:00Z`
- **WHEN** `s1` stores `c1` again, `c1` publishes `a1` with only `style.css` at `12:00:00Z`, and the list is requested twice
- **THEN** both lists hold `a1` without a preview

#### Scenario: One artifact under two identifiers stays one

- **GIVEN** `c1` published `z9`, then `a1`, both with link `https://claude.ai/code/artifact/x1`, and the list recorded both
- **WHEN** `s1` starts `c2`, which publishes `z9` without a link, the transcript of `c1` is deleted, and the list is requested
- **THEN** it holds one entry, not marked as earlier, with link `https://claude.ai/code/artifact/x1`

#### Scenario: A reload keeps the selection across groups

- **GIVEN** the panel lists only the earlier entry `B`, selected from the start, without a key or a click
- **WHEN** a reload brings `B` in the current group, below a newer current entry `C`, and the user presses `O`
- **THEN** `B` is still selected and the browser receives the link of `B`

#### Scenario: No earlier publishes shows no headings

- **GIVEN** the only remembered publish is `a1` of the current conversation
- **WHEN** the panel loads
- **THEN** it lists `a1` and shows neither heading

#### Scenario: Only earlier publishes

- **GIVEN** `c1` published `a1`, title `Report`, and the current conversation `c2` published nothing
- **WHEN** the panel loads
- **THEN** under `This conversation` it shows `No artifacts published in this conversation.`
- **AND** under `Earlier in this session` it lists `Report`

#### Scenario: A resumed conversation returns to the first group

- **GIVEN** `c1` published `a1`, then `c2` published `b2`, and both are remembered
- **WHEN** `s1` stores `c1` again and the list is requested
- **THEN** it holds `a1` not marked as earlier, then `b2` marked as earlier

#### Scenario: A move to a continuation keeps one group

- **GIVEN** `c1` published `a1` and continued into `c1b`, and `s1` stored `c1` and was listed
- **WHEN** `s1` stores `c1b`, `c1b` publishes `a2`, and the list is requested
- **THEN** it holds `a2` and `a1`, neither marked as earlier

#### Scenario: Arrow keys cross the two groups

- **GIVEN** the panel lists current entry `A` and earlier entry `B`, both with preview, and `A` is selected
- **WHEN** the user presses `ArrowDown` and `Enter`
- **THEN** the page of `B` is previewed

#### Scenario: The first row brings its heading into view

- **GIVEN** the two groups in a list longer than the panel, scrolled down, with the second row selected
- **WHEN** the user presses `ArrowUp`
- **THEN** the first row is selected and the list is scrolled to its top, so `This conversation` is visible

#### Scenario: An unreadable earlier transcript keeps its entries

- **GIVEN** `a1` of `c1` is remembered, and the transcript of `c1` changed and cannot be read
- **WHEN** the list of `s1`, which stores `c2`, is requested
- **THEN** the request succeeds and holds `a1`

### Requirement: Remembered values follow the same safety rules

A remembered link SHALL be offered only when it passes the rule for claude.ai links. A remembered page SHALL be previewed only under the local page rules, checked at each list and each preview. A preview request SHALL still name a listed artifact, of either group, never a path.

#### Scenario: A stored foreign link is not offered

- **GIVEN** the memory of `s1` holds an earlier publish with link `https://claude.ai.evil.example/a`
- **WHEN** the list is requested
- **THEN** the entry has no link

#### Scenario: A stored page path follows the preview rules

- **GIVEN** earlier publishes with the stored pages: an existing 20-byte `.html` file, an existing `.json` file, a `.html` file of 16777217 bytes and the relative path `out/index.html`
- **WHEN** the list is requested
- **THEN** only the first entry offers a preview

#### Scenario: A preview of an earlier entry reads its page

- **GIVEN** earlier entry `a1` has a local page with the text `<p>one</p>`
- **WHEN** a preview of `a1` is requested, then a preview of `zz`
- **THEN** the first returns `<p>one</p>` and the second fails with `artifact not found`

### Requirement: The panel opens the account gallery in the external browser

The panel SHALL offer the control `All account artifacts` in every list state: loading, empty, filled, failed, a session of another agent and no session. It SHALL send `https://claude.ai/code/artifacts` to the external browser and nothing else. Keyboard focus SHALL stay in the panel after the use of the control. Nergal SHALL NOT write into the session and SHALL NOT load the gallery itself.

#### Scenario: The gallery control opens the fixed address

- **GIVEN** the panel lists `A`
- **WHEN** the user clicks `All account artifacts`
- **THEN** the external browser receives `https://claude.ai/code/artifacts` once
- **AND** keyboard focus is in the panel

#### Scenario: The gallery control shows without publishes

- **GIVEN** in turn: a list request without answer, an empty list, a failed list, a Codex session and no session
- **WHEN** the panel renders each one
- **THEN** each one shows `All account artifacts`
