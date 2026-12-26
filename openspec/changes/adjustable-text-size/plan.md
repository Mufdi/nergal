# Plan: adjustable text size

## Flow

```mermaid
flowchart LR
  K[keydown] --> G{leader pending, palette or dialog?}
  R[apply step] --> Q1{open quake focused or last zone?}
  Q1 -- yes --> T
  Q1 -- no --> FS{terminal fullscreen?}
  FS -- yes --> T
  FS -- no --> Z{full view open?}
  Z -- yes --> P
  Z -- no --> S
  G -- yes --> X[unchanged]
  G -- no --> M{text size chord?}
  M -- no --> X
  M -- yes --> R
  S[surface from event target or zone atom]
  S -- terminal --> T[terminal_font_size]
  S -- right panel --> P[panel_text_scale]
  S -- other --> N[nothing]
  Q[palette, ui.action] --> R
  U[Settings, settings.set] --> T & P
  T --> F[rebuild cell metrics, fit, resize PTY]
  P --> C[CSS variable on root]
```

## Decisions

1. **Panel scaling: a CSS variable applied to text only.** Root holds `--panel-text-scale`. Right panel roots carry `data-text-scope="panel"`. Inside a scope, global CSS sets the root font size, the named size variables (`--text-xs`, `-sm`, `-base`, `-lg`), each arbitrary size class (px and rem, `placeholder:` included) and `leading-[18px]`. Every scoped value is a literal default times the scale, for example `calc(0.75rem * var(--panel-text-scale, 1))`. It never reads the variable it redefines, which would be a CSS cycle.
   - CSS `zoom` on the panel content lost. It is a few lines, but it changes geometry. Popover placement compares element rects with `window.innerHeight` (`src/components/plan/AnnotatableMarkdownView.tsx:230`). The native page is placed from element rects (`src/components/browser/BrowserHost.tsx:80`). Portaled popups escape the zoomed subtree. The code cannot prove how WebKitGTK and CodeMirror report coordinates under `zoom`.
   - Rewriting the pixel classes to variables lost. It edits about 800 class strings in about 90 files, which collides with the other changes of this batch, for the same behaviour.
   - Cascade: a scoped class rule outranks every utility, including a `md:` size that `cn` keeps next to it. So the `md:text-sm` and `md:text-xs` rules are repeated in scope, in their media query, after the arbitrary rules, with the same specificity.
   - Cost of the choice: a new size class needs a CSS rule. A guard test reads `src/components`, including `ui/`, and `src/lib/panelRowClasses.ts`, and fails on an arbitrary size (with its variant prefix) without a rule, on a `md:` size without a later scoped rule, on a named size without a scoped variable, and on a scoped variable that references itself.
2. **Terminal unit is pixels, panel unit is percent.** The panel mixes 7 to 14 px sizes, so one pixel number has no meaning there.
3. **Chords match the typed character, plus codes for the numpad and digit 0.** A code-only match lost: `+` and `-` are on the right bracket and slash keys on a Latam layout, and on the equal and minus keys on US. The registry shows `ctrl+plus`, `ctrl+minus` (not parseable on purpose, like `ctrl+}`) and `ctrl+0`. The `=` alias needs no Shift and the physical equal key, because Latam types `=` with Shift+0.
4. **No `app` scope.** Under `keyboard_ownership: "agent"` the chords still resize, as the user decided for the terminal.
5. **Frontend-owned config, written per key,** like the reading flags. No new command, no backend-owned key.
6. **Native browser page: out of scope** (proposal Non-goals). With a page focused, its keys stay in the page: no chord here builds a browser intercept, because `kindFor` returns none for these entries.

## Verified codebase facts (do not re-assume)

- The dispatcher handles a pending leader, including raw passthrough, before everything else: `src/hooks/useKeyboardShortcuts.ts:84`. Palette and dialog guards: `src/hooks/useKeyboardShortcuts.ts:235`, `src/hooks/useKeyboardShortcuts.ts:243`. Registry loop: `src/hooks/useKeyboardShortcuts.ts:309`.
- Layout dependent precedent: `}` matches `e.key` or a code, only without an override: `src/hooks/useKeyboardShortcuts.ts:294`.
- `parseKeys` returns null for tokens outside the code table: `src/lib/keymap.ts:70`. `formatKeyParts` upper-cases unknown tokens, so `plus` and `minus` need cases: `src/lib/keymap.ts:146`. `/` maps to code Slash (`src/lib/keymap.ts:7`), which is the Latam `-` key.
- No default binding uses `ctrl+0`. `leader 0` is `expand-zen` in the chord namespace (`src/stores/shortcuts.ts:862`). Ctrl+Shift+0 is the browser toggle (`src-tauri/src/browser.rs:34`).
- Overrides apply over the registry: `src/stores/shortcuts.ts:1049`.
- Zones come from `data-focus-zone`: `src/lib/focusZoneSync.ts:9`. The linear and clickup zones are not in that list, so the scope attribute, not the zone, identifies the panel.
- Terminal font size is the constant `TERM_FONT.size` 13: `src/components/terminal/theme.ts:88`. Metrics and atlas are rebuilt and refit in `restyleTerminals`, only when cell dimensions change: `src/components/terminal/terminalService.ts:299`.
- `cellCssWidth` caches by device pixel ratio only, so a size change must clear the cache: `src/components/terminal/terminalService.ts:575`. It sets the pane minimum width: `src/components/terminal/TerminalManager.tsx:123`.
- A closed quake hides with `visibility` (`src/styles/globals.css:1183`), so it keeps its layout size. Reopening on the same shell does not fit (`src/components/quake/QuakeTerminal.tsx:108`); `setRegionVisible` only repaints (`src/components/terminal/terminalService.ts:412`). So a size change must fit it while closed.
- A starting terminal measures its metrics before `spawn` (`src/components/terminal/terminalService.ts:744`) and joins `entries` only after attach (`src/components/terminal/terminalService.ts:867`). A loop over `entries` misses it.
- A cell size change alone makes a new resize request: `src/components/terminal/pixelGeometry.ts:29`.
- `migrateKeymapOverrides` drops an override that collides with any default (`src/lib/keymapMigration.ts:41`), and startup saves the result (`src/App.tsx:206`).
- The registry loop does not test `metaKey`: `src/hooks/useKeyboardShortcuts.ts:312`.
- `cn` uses `twMerge`, which keeps `md:text-sm` beside `text-[11px]`: `src/components/ui/textarea.tsx:10`, `src/components/git/chips/FilesChip.tsx:349`, `src/components/git/chips/StashesChip.tsx:409`. The `sm` button uses `text-[0.8rem]`: `src/components/ui/button.tsx:26`.
- `expand-zen` opens a full view without moving focus and ignores fullscreen (`src/stores/shortcuts.ts:862`). `toggleQuake` ignores full views (`src/stores/shortcuts.ts:335`). `isZenCovering` reports only that a full view is open, not that it is on top: `src/lib/zenCover.ts:3`.
- Paint order, top first: fullscreen terminal `z-[48]` (`src/components/layout/terminalFullscreenClass.ts:2`), quake `z-[45]` (`src/components/quake/QuakeTerminal.tsx:181`), full view `z-40` (`src/components/zen/ZenMode.tsx:155`). The wrappers between them set no `z-index`. So a fullscreen terminal also hides quake; both use the terminal size, so rules 1 and 2 give the same result. The quake source comment about full views at `z-50` is out of date.
- `fit` returns early for a container without layout (`display:none`): `src/components/terminal/terminalService.ts:1893`. Showing a terminal through `showTerminal` fits and repaints: `src/components/terminal/terminalService.ts:655`. `fitAllPanes` covers panes only (`src/components/terminal/terminalService.ts:571`); quake needs `fitActive("quake")` (`src/components/terminal/terminalService.ts:953`).
- A main terminal waits for the config before its first measure: `src/components/terminal/terminalService.ts:691`. A quake shell does not wait, so the size must be applied from a config subscription.
- Markdown views set `text-[12px]` on the same element that gets `max-w-[100ch]`, so the column follows the text: `src/components/plan/MarkdownView.tsx:112`, `src/components/plan/readingWidth.ts:11`.
- Editor themes hard-code pixels: `src/components/editor/CodeEditor.tsx:165`, `src/components/linear/LinearVaultNote.tsx:41`, `src/components/git/ConflictsPanel.tsx:84`, `src/components/git/ConflictsPanel.tsx:119`. Fixed diff line height: `src/components/plan/DiffView.tsx:716`, `src/components/git/PrViewer.tsx:950`. Panel CSS pixel sizes: `src/styles/globals.css:1016`, `src/styles/globals.css:1047`.
- Scope roots: right panel `src/components/layout/Workspace.tsx:447`; full views `src/components/zen/ZenMode.tsx:155`, `src/components/zen/ZenMode.tsx:166`, `src/components/zen/ZenMode.tsx:200`; detail cards `src/components/linear/LinearTaskDetail.tsx:266`, `src/components/linear/LinearVaultDetail.tsx:133`, `src/components/clickup/ClickUpTaskDetail.tsx:205`; portaled browser host `src/components/browser/BrowserHost.tsx:240`.
- A new action id needs a ledger row and a `ui.action` row, or Rust tests fail: `src-tauri/src/ctl/coverage.rs:869`, `src-tauri/src/ctl/commands/ui_actions.rs:135`, `src-tauri/src/ctl/coverage_tests.rs:9`, `src-tauri/src/ctl/commands/ui_actions_tests.rs:50`.
- Settable integers use `bounded`: `src-tauri/src/ctl/commands/settable.rs:73`. Every config leaf must be classified (agent-control spec). Frontend-owned keys must not enter `src-tauri/src/commands/config_misc.rs:21`.

## Execution order

1. **Config** (`src-tauri/src/config.rs`, `settable.rs`, `src/lib/types.ts`, `src/stores/config.ts`): two `u16` fields with serde defaults 13 and 100. Optional in TypeScript, so existing fixtures compile. Risk: a negative hand edit makes the config unparseable; the existing backup path covers it.
2. **Store** (new `src/stores/textSize.ts`): limits, clamped reads, step to the next multiple of the step, reset, one-key save, no-op before config load or at a limit. Surface resolver, in this order: an open quake (`quakeOpenMapAtom` of the active session) whose zone holds the target, or is `focusZoneAtom` when there is no event, gives terminal; then `terminalFullscreenAtom` gives terminal; then `isZenCovering` gives panel; then quake or terminal zone of the target; then `data-text-scope`; then, for a body target or no event, `focusZoneAtom`; else none. Chords, palette and `ui.action` all use it. Pure chord matcher.
3. **Terminal** (`terminalService.ts`, `theme.ts`): subscribe to the config atom at module level; on a new size set `TERM_FONT.size` and clear the width cache. For every entry, rebuild metrics and atlas, `fit` it (also in a closed quake) and repaint it when its container is displayed. Never filter by `entryOnScreen`. Each entry records its font size; before the final `fit` of a start (`src/components/terminal/terminalService.ts:883`), rebuild when it differs. Risk: a canvas resize clears it; always repaint after fit. Make `TerminalManager` re-render its pane minimum on a size change.
4. **Shortcuts** (`shortcuts.ts` at the end of the registry so overrides win, `useKeyboardShortcuts.ts`, `keymap.ts` labels): in the loop the three ids skip a press with `metaKey` and take the surface from the event target. The default matcher for typed characters and numpad runs after the loop, only for actions without override. Numpad `0` requires the typed `0`, so NumLock off stays Ctrl+Insert. Registry handlers (palette, `ui.action`) call the resolver without an event and move no focus. In `keymapMigration.ts`, the default of `text-size-reset` is not a collision; the other entries keep the drop rule. The entries stay last, so the kept override matches first.
5. **Ledger** (`coverage.rs`, `ui_actions.rs`): three rows, class `Zone`, rule `Never`.
6. **Panel CSS** (`globals.css`, `App.tsx`, scope roots, editors): set the variable next to `panelGlow` (`src/App.tsx:278`). Editors use `calc(Npx * var(--panel-text-scale, 1))` and request a measure when the scale changes. Do not scale the scratchpad editor or the avatar initials (`src/components/linear/LinearTaskView.tsx:1036`).
7. **Settings** (`SettingsPanel.tsx` `AppearanceSection`): two selects, terminal 8 to 32, panel 80 to 160 in steps of 10. A current value outside the list is added as an option.
8. **Docs**: `docs/shortcuts.md` shadow entry: Ctrl+`-`, `+`, `0`; agent undo stays on Ctrl+Shift+`-`; `leader .` forwards Ctrl+`-`. Add the three bindings to `docs/patterns.md` §1.

## Measure in the walk

WebKitGTK behaviour that the code cannot prove. Use a Latam and a US layout.

- `event.key` is `+` and `-` with Ctrl held. Fallback: match the codes of both layouts (equal, right bracket; minus, slash), accepting the US `]` and `/` overlap, and ask the user first.
- CodeMirror line positions and cursor stay aligned after a live scale change. Fallback: rebuild the view on scale change.
- At 160 %, rows with fixed height (tab bar, chips, list rows) do not clip. Fallback: lower the maximum to 140 or give the clipped row a minimum height.
- Computed sizes of the commit box, its placeholder and a small button at 100 and 150 (window wider than 768 px).
- Quake closed during a size change, then reopened.
- At sizes 8 and 32, no cut row or column, and the cursor sits on its cell.
