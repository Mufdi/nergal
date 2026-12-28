# Plan: artifacts-panel

## Decisions

- **Preview: two nested `srcdoc` frames, both with an empty `sandbox`.** The outer document holds only a policy meta, a fixed layout style and the inner frame, whose `srcdoc` is the untouched page. The outer policy's `frame-src 'none'` stops every navigation of the inner frame, for any markup.
  - Alternative: strip links with `DOMParser`. Lost: it misses `template` shadow roots and can parse differently from the frame.
  - Nergal has no HTML viewer to reuse: the only page frame takes http(s) URLs (`src/components/browser/BrowserIframeView.tsx:12-18`), and `.html` files open as source (`src/components/editor/CodeEditor.tsx:59-61`).
  - Alternative: the browser panel. Lost: it refuses `file:` (`src-tauri/src/browser.rs:62-66`).
  - Alternative: scripts, fonts or media on. Lost: the frames inherit the window policy (`src-tauri/tauri.conf.json:15`, pinned by `src-tauri/src/csp_tests.rs:8-17`), and widening it weakens the main window.
  - Cost: the preview header says `Scripts, fonts, media and remote content are off. Open the link for the live page.`
  - Accepted limit: a `dns-prefetch` hint was not tested. The page author is the user's agent, which already has network access.
  - A 1.5 KB page of nested SVG `<use>` used 15 GB in the security probe, and the frames share the web process of the main window. `src/components/artifacts/previewWeight.ts` measures what the references draw and refuses the page before a frame exists. The limit is 20,000 elements: 100,000 blocked the window for 4 s. Alternatives: a web process per preview (too large for this change), or removing every `<use>` (breaks icon sprites).
  - Accepted limit: other ways to make a page slow to draw, such as heavy CSS effects or an animated reference, are not measured.
- **The backend parses the transcript on demand.** Alternative: a tailer or a DB index. Lost: more state for a list that is read when the panel is open.
- **Read the whole continuation chain.** Alternative: only the resolved transcript. Lost: a background copy holds part of the history and its own `subagents/`.
- **The list reply names the stored conversation id.** The panel closes the preview only when that id changes. Alternative: close on `session_start`. Lost: a nested `claude -p` or a compaction also sends it.
- **The preview command takes `artifact_id`, not a path.** The frontend can then never ask for an arbitrary file. The backend keeps the last listing, because the largest transcripts take seconds to scan; a preview outside it scans again.
- **Reload on mount, `stop`, `subagent_stop` and `session_start`.** Alternative: `post_tool_use`. Lost: its hook matcher excludes the publish tools (`src-tauri/src/setup.rs:40-45`).
- **External browser, not the browser panel.** Markdown links already do this (`src/components/ui/ExternalMarkdownLink.tsx:16-20`), and that browser holds the claude.ai login.
- **A `tool` view panel, list and preview inside it** (`openspec/specs/panel-categories/spec.md`). Alternative: a tab per artifact. Lost: tab persistence code for no request.
- **No entry in the ctl `panel.open` views.** `ui.action` already reaches the new action.

## Verified codebase facts

Transcript records (checked on this machine, shapes only):

- Built-in tool: `tool_use` named `Artifact`. A publish result carries `toolUseResult` with `artifact_id`, `url`, `path`, `title`, `seq`, `version`. Reads and lists carry no `artifact_id`. An error carries a string.
- `path` can be `.json` (canvas manifest). URLs have the forms `https://claude.ai/artifact/…` and `https://claude.ai/code/artifact/…`.
- Server: `mcp__claude-artifacts__publish_files`. Input: `files[].as`, `files[].path`, optional `slug`, `title`. `toolUseResult` is a list; the first text block is JSON with `slug`, `url`, `title`, `seq`, `version`.
- No `publish_version` or `edit_version` record exists here. Parse them like `publish_files`.
- Subagent publishes live in `<conversation id>/subagents/`, beside `<conversation id>.jsonl`.
- Each record has `timestamp` (ISO 8601) and `tool_use` pairs with `tool_result` by `tool_use_id`.
- Every local publish path seen here is absolute.
- Not verified: `artifact_id` equals `slug`. No artifact here was published by both routes, so the merge also matches the link. Both routes mostly return the `/artifact/` form. Accepted limit: different ids and different link forms show twice.
- One continued conversation checked here: the copy shares 66 of the 920 record ids of its predecessor, and has its own `subagents/` (3 files against 6).

WebKitGTK (probe with the 4.0 typelib, offscreen window, window-like policy):

- A `srcdoc` frame renders under `frame-src http: https:`.
- In one sandboxed frame, a click on a link loads the remote page, also from a declarative shadow root.
- With the two frames, the same clicks, and a `#s` link, send no request and keep the page.
- Refresh meta, remote image, remote CSS, preload, prefetch and preconnect open no connection.

Code:

- `find_transcript(id, dirs)` finds `<id>.jsonl` (`src-tauri/src/agents/claude_code/conversation.rs:56-65`). `continuation_ids` follows `continued-in` markers forward (`:165-180`, public). `find_predecessor(id, path)` steps one conversation back (`:133-143`). `find_transcript` and `find_predecessor` are private. `projects_dirs` honours `CLAUDE_CONFIG_DIR` (same file, `:203-220`).
- The session row holds `agent_id` and `agent_internal_session_id` (`src-tauri/src/db/sessions.rs:47-62`). The transcript marker is `get_session_transcript` (`src-tauri/src/db/transcripts.rs:52-54`).
- Every Tauri command needs one `TAURI_COMMANDS` row, and every shortcut id one `SHORTCUT_ACTIONS` row (`src-tauri/src/ctl/coverage_tests.rs:14-44`). Each shortcut id also needs an `ActionRow` (`src-tauri/src/ctl/commands/ui_actions_tests.rs:30-52`; model at `ui_actions.rs:470-476`).
- Palette-only actions use `keys: ""` (`src/stores/shortcuts.ts:1014-1022`).
- A locked test pins the last two top bar buttons as `crosssession`, `agentactivity` (`src/stores/agentActivityKeys.test.ts:74-85`).
- Panel registry: `TabType`, label, category, singleton list (`src/stores/rightPanel.ts:14`, `:23`, `:41`, `:77`), top bar list and buttons (`src/components/layout/topBarPanels.ts:10-22`, `TopBar.tsx:203-218`), tab icons (`src/components/ui/TabBar.tsx:40`), view switch (`src/components/layout/RightPanel.tsx:427`).
- The top bar tooltip prints `(shortcut)` always (`src/components/layout/TopBar.tsx:830`).
- List navigation model: `data-nav-selected` cursor, window `keydown` guarded by the panel zone, `PanelHintFooter` (`src/components/agentactivity/AgentActivityPanel.tsx`). Mount focus goes through `focusIfPanelZone` (`src/lib/panelFocus.ts`).
- A focused frame swallows shortcuts. `BrowserIframeView.tsx:33-45` blurs it on mouse leave and focuses its own host, `[data-browser-host]`.
- The list keys ignore targets outside `[data-focus-zone='panel']` (`src/components/agentactivity/AgentActivityPanel.tsx:82`).
- The conversation id is stored only for a top-level `SessionStart`, before `hook:event` reaches the window; the event is sent for every one (`src-tauri/src/hooks/server.rs:1685-1690`, `:1819-1822`). The hook has no matcher (`src-tauri/src/setup.rs:8-15`). The window receives `session_start` (`src/stores/hooks.ts:223`).
- `runAgentInitiated` marks agent calls, and `togglePanel` then opens without focus (`src/stores/shortcuts.ts:219-226`, `:251`).
- `shell:allow-open` is granted (`src-tauri/capabilities/default.json:7`).

## Execution order

1. `src-tauri/src/agents/claude_code/artifacts.rs` (new, tests in `artifacts_tests.rs`). `collect(transcripts)` reads each file and every `.jsonl` under its `subagents/`.
   - Stream line by line; transcripts reach hundreds of MB. Parse only lines that name `Artifact`, `mcp__claude-artifacts__`, `artifact_id`, or a pending `tool_use_id`. Bad lines are skipped.
   - Merge by id, or by a link that passed the filter; a missing link never merges. Merge in timestamp order. Built-in tool: page = `path`; a result with `files_written` sends one part of an artifact, so its `path` is the page only when it was served as `index.html`, and any other part keeps the earlier page. `publish_files`: page = the entry whose `as` is `index.html`; a call without it keeps the earlier page. A relative path is no page. `publish_version`, `edit_version`: no page.
   - Version: `v<seq>`, else the first 8 characters of `version`. Title: result title, else earlier title, else `Untitled artifact`.
   - Link filter with the `url` crate, per the spec.
2. `src-tauri/src/commands/artifacts.rs` (new). `list_published_artifacts(session_id)` and `read_published_artifact(session_id, artifact_id)`, both `async`: copy the row values, drop the DB guard, then `spawn_blocking`. The core takes `projects_dirs` for tests. The list returns `{ conversation, entries }`; `conversation` is the stored id.
   - Chain: the stored id, its predecessors (at most 10) and its `continuation_ids`. Validate the stored id with `is_valid_conversation_id`.
   - Unknown or non-Claude session, no stored id, or no transcript file: empty entries. An existing main transcript that cannot be opened: error. An unreadable subagent file is skipped.
   - Returned fields: `id`, `title`, `version`, `published_at`, `url` (nullable), `has_page`. No path leaves the backend.
   - Risk: a FIFO or a huge file. Check `is_file` before the open and read at most 16 MiB + 1.
   - Register in `commands/mod.rs`, `lib.rs`, and `ctl/coverage.rs` (`NotAgentFacing`, with a reason). Make `find_transcript` and `find_predecessor` `pub(crate)`.
3. `src/components/artifacts/previewDocument.ts` (new). Returns the outer document: policy meta, a `<style>` (`html,body{margin:0;height:100%}` and `iframe{display:block;border:0;width:100%;height:100%;background:#fff}`), then the inner `iframe sandbox=""` with the page as `srcdoc`. The panel frame gets `h-full w-full border-0 bg-white`.
   - Risk: the page breaks out of the attribute. Escape `&` first, then `"`.
4. `src/components/artifacts/ArtifactsPanel.tsx` (new). List, preview, states, hints, `listen("hook:event")` with cleanup.
   - Key the content by session id, so a session change starts from the list.
   - Number each list and preview request, and apply only the newest reply. Every close of the preview (`Escape`, Back, conversation change) also advances the preview number.
   - The open preview keeps its own entry, page and conversation id. A reload changes it only by closing it on another conversation.
   - The list selection is an entry id; a removed id falls back to the first entry.
   - Before the first reply, show `Loading…`, not the empty message. Without an active session, call nothing.
   - Unlisten also when `listen` resolves after unmount.
   - On mouse leave of a focused frame, blur it and focus the panel root (`tabIndex={-1}`, inside the panel zone).
   - Mount focus only through `focusIfPanelZone`.
5. Registry edits (facts above), button after `browser` with icon `AppWindow`; hide the tooltip parentheses when `shortcut` is empty. Action `open-artifacts`, `keys: ""`, `togglePanel`. `ActionRow` class `View`, rule `Never`; coverage `Covered("ui.action")`.
6. `docs/patterns.md` (panel list and its keys) and `docs/architecture.md` (one line on the data path).

## Builder coordination

One Builder. Overlaps with open branches, all small additive edits:

- `ui-fixes`: `shortcuts.ts`, `TopBar.tsx`, `RightPanel.tsx`.
- `fri-756`: `shortcuts.ts`, `ui_actions.rs`, `ctl/coverage.rs`, `docs/patterns.md`.
- `fri-723`, `pr-branch`: `lib.rs`, `commands/mod.rs`, `ctl/coverage.rs`, `docs/patterns.md`.
- `picker-context`: `lib.rs`.
- Base branch `spec-tabs` locks its own tests; this change edits none of them.
