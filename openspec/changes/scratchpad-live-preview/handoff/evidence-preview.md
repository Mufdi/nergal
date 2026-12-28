# Evidence: preview extension (groups 9 to 11)

- Red: this block did not run the locked tests against the stubs; that step belongs to the test writer.
- Green: `pnpm vitest run src/lib/livePreview src/components/plan`: 10 files, 86 tests passed.
- `npx tsc --noEmit`: no errors at the time of the run.
- A temporary probe (removed) printed the drawn lines for closed headings, nested quotes and emphasis, tasks in ordered lists, embeds, images inside links, addresses in angle brackets, lazy list lines and code inside link text, and checked what `Ctrl+click` opens on each.
- The files of `handoff/.red-tests` are unchanged (hash compare).
- Not verified: the look in WebKitGTK and the theme colors. happy-dom has no layout (tasks 13.3 and 13.4).

## Choices the specs do not fix

- An embed (`![[x]]`) stays as source.
- A wikilink or a bare address inside code is neither styled nor opened.
- `ExternalMarkdownLink` now opens `obsidian://` addresses in all its users, as task 11.2 moves that rule into the shared function.

## Wiring (group 12)

- `previewMarkdown()` replaces `markdown()`, always on.
- `livePreview()` goes in the mode compartment; it brings its theme.
- `markdownLinkClicks({ openHref: openMarkdownHref, openWikilink })` replaces `obsidianWikilinkClickExtension()`. `openWikilink(note, heading, block)` resolves the vault name and calls `openObsidianHref(buildObsidianUri(...))`. The click is consumed even without a vault.

## Group 12: wiring

- Red: the lead reported 8 failing tests in `scratchpadPreviewWiring.test.tsx` before this block; it was not run here before the change.
- `pnpm vitest run src/components/scratchpad src/lib/livePreview src/stores/scratchpad`: 10 files, 90 tests passed.
- `npx vitest run`: 444 files, 3572 tests passed, no unhandled errors. `npx tsc --noEmit`: clean. `pnpm build`: passed.
- A first full run had 2 unhandled rejections from `externalMarkdownLink.test.ts`: the change of task 11.2 made `ExternalMarkdownLink` load `stores/obsidian` through `openMarkdownHref`. The two Obsidian address functions moved to `src/lib/markdown/obsidianHref.ts`, and `obsidianMarkdown.ts` re-exports them.
- The mode is `livePreviewAtom` in `src/stores/livePreview.ts`, and `LivePreviewToggle` takes `live` and `onToggle`, so vault notes and spec artifacts can use both.
- `toggleMarkdownPreview` recognizes only the scratchpad panel; another editor with live preview has to be added there.

## Only a walk can prove

- Scroll position and selection across a mode switch, and a drag selection over hidden symbols.
- The button: focus kept in WebKitGTK, no drag of the panel, the tooltip with the key above the panel.
- `leader Shift+M` with the real keyboard, accents and `ñ` in styled text, up and down through headings, and every theme.
