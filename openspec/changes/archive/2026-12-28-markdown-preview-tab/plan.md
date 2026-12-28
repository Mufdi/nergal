# Plan: markdown-preview-tab

## Decisions

- **Hide with `visibility`, overlay the preview.** The editor box keeps its size; Preview sits absolutely on top. Rejected: unmount (loses undo and scroll); `display: none` (WebKit can drop the scroll position and CodeMirror cannot measure).
- **Mode in the tab data, `subTab: "preview"`.** Reuse `setTabSubTabAction`. Rejected: a new atom keyed by tab id (needs its own pruning).
- **Toggle: two pills in a strip above the editor, left aligned.** Copy the `ChipStrip` pill with `aria-pressed` and a tooltip with the chord hint. Left aligned keeps it clear of the `Saved` badge. Rejected: a button in the panel header (that header belongs to every tab type).
- **One key, `leader shift+m`.** New features are born in the leader (`docs/shortcuts.md`). Rejected: `Shift+←/→`, the chip pattern, because in Source the editor uses it to select text.
- **Focus moves in the action, not in an effect.** After the mode write, the action focuses the shown view in the next frame only when the zone is `panel` and the caller is not an agent. Same rule as `openPanel`.
- **Limit of 262,144 characters, no override.** Measured with production React in Node, mixed markdown: 64 KB 0.5 s, 128 KB 0.95 s, 256 KB 2.0 s, 512 KB 5.6 s, 1 MB 20 to 50 s (loaded machine, WebKit DOM cost not included). Rejected: no limit (freezes the UI); a "render anyway" button (extra state for a rare case).
- **Frontmatter as a fenced block.** Rejected: hide it (content disappears); a new remark plugin (new dependency).
- **Filter Obsidian links in the Rust command, not in the renderer.** It is the only way out for every caller. Parse with the `url` crate, require the form in the spec, and rebuild the address from the decoded `vault`, `file` and fragment. Rejected: a filter in the preview (the other views stay open); prefix tests (case, encoding and dot segments pass); forwarding the input (Obsidian may parse it differently). No caller needs another action or `nergal://`, so there is no second entry. A hand-written `obsidian://open?path=…` link stops working.
- **A repeated line does not move the cursor.** `terminal-wezterm` already requires this for a repeated Ctrl+click. Rejected: moving on every open (contradicts that spec).
- **Images and links as `MarkdownView` does them.** A click on a relative image shows a broken image, because the path resolves against the app origin, not the disk. Accepted: no file access is added.

```mermaid
stateDiagram-v2
  [*] --> Source
  Source --> Preview: toggle
  Preview --> Source: toggle
  Preview --> Source: open with a line number
  Preview --> Source: reopen a closed tab
```

## Verified codebase facts

- A file tab renders `FileTabEditor`, keyed by owner, tab, session and path, so a `subTab` change does not remount it: `src/components/editor/FileTabEditor.tsx:10-20`.
- `CodeEditor` builds the view in one effect that depends on `gotoLine` and theme, and focuses it when the zone is `panel`: `src/components/editor/CodeEditor.tsx:140-193`, `src/components/editor/CodeEditor.tsx:179`.
- The current text is `record.text`; disk refreshes reach the view and `record`: `src/components/editor/CodeEditor.tsx:124-132`.
- The conflict notice sits above the editor box, and its buttons focus the view: `src/components/editor/CodeEditor.tsx:196-199`, `src/components/editor/CodeEditor.tsx:221-253`.
- Save works without editor focus through the `nergal:save-file` event: `src/components/editor/CodeEditor.tsx:135-138`, `src/stores/shortcuts.ts:704-706`.
- `setTabSubTabAction` writes `data.subTab` in the active session only; spec tabs use it: `src/stores/rightPanel.ts:347-357`.
- A reopen keeps the closed tab's `data`: `src/stores/rightPanel.ts:361-376`.
- A repeat open merges only `line` into an existing tab's data: `src/stores/rightPanel.ts:173-183`.
- `openFileTab` has a dirty-tab branch that can activate a tab of another session and never applies the line: `src/lib/openFileTab.ts:54-70`. The match branch is `src/lib/openFileTab.ts:71-77`.
- The deep link open-file route opens the tab itself: `src/lib/deepLinkRouter.ts:435-442`. Terminal links use `openFileTab`: `src/components/terminal/linkClick.ts:71`, `src/components/terminal/linkClick.ts:108`.
- `MarkdownView` takes `content` and `gateRemoteImages` and applies the reading width: `src/components/plan/MarkdownView.tsx:107-113`. Its component map is rebuilt on each render, so a parent render would remount its DOM: `src/components/plan/MarkdownView.tsx:114-210`.
- The gated image renders no `img` before a click: `src/components/plan/MarkdownView.tsx:82-105`.
- `ExternalMarkdownLink` opens only `http`, `https`, `mailto` and `tel`: `src/components/ui/ExternalMarkdownLink.tsx:15-19`.
- Panel arrow keys scroll the first `[data-scrollable]` element of the panel: `src/components/layout/RightPanel.tsx:157-181`.
- The right panel has `data-text-scope="panel"`, so markdown text classes follow the panel text size: `src/components/layout/Workspace.tsx:456`. Reading mode reaches `MarkdownView` through its atom: `src/stores/readingMode.ts:24`.
- An agent run is visible to a handler through `isAgentInitiated()`: `src/stores/shortcuts.ts:211-230`.
- Every shortcut id needs one row in `ACTIONS` and one entry in the coverage ledger, and both must agree: `src-tauri/src/ctl/commands/ui_actions_tests.rs:29-36`, `src-tauri/src/ctl/coverage_tests.rs:34-44`, `src-tauri/src/ctl/coverage_ui_actions_tests.rs:14-20`.
- `obsidian_open_uri` checks only a scheme prefix, then opens: `src-tauri/src/commands/obsidian.rs:58-73`. The `url` crate is a dependency: `src-tauri/Cargo.toml:49`. Two tests of the old check: `src-tauri/src/commands/config_misc.rs:214-231`, and their import at `src-tauri/src/commands/config_misc.rs:160`.
- Its callers, all JavaScript:
  - Text path, `openObsidianHref` (`src/lib/markdown/obsidianMarkdown.ts:43-47`): `src/components/plan/MarkdownView.tsx:166`, `src/components/plan/AnnotatableMarkdownView.tsx:103`, `src/components/session/TranscriptViewer.tsx:74`, `src/components/obsidian/ObsidianNoteView.tsx:93-104`, `src/components/scratchpad/obsidianWikilinkExtension.ts:36`.
  - `openInObsidian`, with an address built by the backend: `src/lib/obsidian.ts:3-15`, `src-tauri/src/obsidian/paths.rs:37-61` (`url_encode` is at `src-tauri/src/obsidian/paths.rs:63-74`).
  - Settings "Open vault", `vault` only: `src/components/settings/SettingsPanel.tsx:685-686`.
- The app writes only `obsidian://open` with `vault`, `file` and a `#` fragment: `src/lib/markdown/remarkObsidianLinks.ts:10-20`. No caller sends `nergal://`: the views pass only `obsidian://` hrefs (`src/lib/markdown/obsidianMarkdown.ts:36-38`).
- The command is not open to agents: `src-tauri/src/ctl/coverage.rs:485-487`.
- `ui.action` reports `effect: true` unless `noEffectReason` knows the id: `src/lib/ctl/uiAction.ts:14-27`, `src/lib/ctl/uiAction.ts:51-65`.
- A line open merges `line` only into a clean tab, and the cursor moves only in the build effect, so in a mounted editor only for a different line; a tab that comes back on screen mounts again and applies the line it holds, as today (`openspec/specs/terminal-wezterm/spec.md:1977-1980`): `src/stores/rightPanel.ts:173-183`, `src/components/editor/CodeEditor.tsx:180-193`.
- `leader shift+m` is free; `leader m` is Complete Merge: `src/stores/shortcuts.ts:997`.

## Execution order

1. `src/lib/markdownPreview.ts` (new): the name check (`.md`, `.markdown`), the limit, the frontmatter rewrite (only a `---` block on line 1 with a closing `---`, `\n` or `\r\n`; wrap in a `yaml` fence of tildes one longer than the longest tilde run in the block, at least four), and the toggle action with the focus rule. Risk: a focus call before the view is visible; do it in the next frame.
2. `src/components/editor/MarkdownPreview.tsx` (new): the toggle strip and the preview surface. The surface is focusable (`tabIndex -1`), has `data-scrollable`, `bg-card`, and its own scroll. Memoize the rendered markdown on the text, so saves and notices do not reset a revealed image. Render it only while Preview shows.
3. `src/components/editor/CodeEditor.tsx`: read the mode from the active session's tab; wrap the editor box, hide it with `invisible`; on Preview blur any focus inside the box; where the editor takes focus (view build, conflict buttons) focus the preview instead while Preview shows. Risk: autosave regressions; do not touch the attach, save or build effect dependencies.
4. `src/stores/rightPanel.ts`: `setTabSubTabAction` takes an optional `sessionId`, as `setDirtyAction` does; `reopenTabAction` drops `subTab` for file tabs only.
5. `src/lib/openFileTab.ts` and `src/lib/deepLinkRouter.ts`: when the request has a line, set a markdown tab to Source with `setTabSubTabAction`, in the dirty, cross-session and match branches. Do not touch the line or the build effect. Do not put this in `openTabAction`: the dirty branch passes the old `line`.
6. `src/stores/shortcuts.ts`: entry `toggle-markdown-preview`, `leader shift+m`, category `panel`, group `surfaces`. It does nothing unless the active tab is a markdown file tab.
7. `src-tauri/src/ctl/commands/ui_actions.rs` (class `View`, rule `Never`) and `src-tauri/src/ctl/coverage.rs` (`Covered("ui.action")`). Cargo runs only through the batch wrapper.
8. `docs/patterns.md` §1.3: add the chord to the leader list.
9. `src-tauri/src/commands/obsidian.rs`: replace `is_allowed_scheme` with one function that returns the rebuilt address or an error; use `url::form_urlencoded` after replacing `+` with `%2B`, so a literal plus survives. Make `url_encode` `pub(crate)`. New tests in a new file next to it; delete the two old tests in `config_misc.rs`.
10. `src/lib/markdown/obsidianMarkdown.ts`: on error, `openObsidianHref` sets an error toast `Link not opened` through `appStore` and `toastsAtom`.
11. `src/lib/ctl/uiAction.ts`: a `noEffectReason` case for `toggle-markdown-preview`.

Overlaps: the branches named in the common brief are already in the base. `deps-majors-npm` (jotai 3, TypeScript 7) merges later: use plain atoms only, no `atomFamily` or `loadable`.

No locked test needs an edit. `src/stores/shortcuts.test.ts`, `src/lib/openFileTab.test.ts`, `src/stores/rightPanelFileLine.test.ts` and the Rust ledger tests are in older `.red-tests` lists: add new test files instead.
