## 1. Label decision helper

- [x] 1.1 Test (Red): scenarios "Label shows on a single pane", "Fullscreen single pane hides the label", "Fullscreen with two panes keeps the label" (`paneFrameDrawn(true, true)` is true), "Empty pane shows no label", "Focus moves the primary color", "Label is muted when another zone has focus". Cases for `paneLabel`: `frameDrawn` false returns `visible` false. Null or empty text returns `visible` false. `accent` true returns tone `primary`. `accent` false returns tone `muted`. A drawn frame with text `api` returns `{ visible: true, text: "api", tone: "primary" }` when `accent` is true. File: `src/lib/paneLabel.test.ts`.
- [x] 1.2 Create `src/lib/paneLabel.ts` with `paneLabel({ text, frameDrawn, accent }) -> { visible, text, tone }`. No comments unless a WHY is needed.

## 2. Frame class

- [x] 2.1 Test (Red): scenarios "Single pane frame", "Terminal rows are not hidden", "Fullscreen with two panes". Update the pinned token set in `paneFrameClass.test.ts`: replace `p-2` with `px-2`, `pb-2`, `pt-4`. This is a deliberate change to the existing test. Add tests for `paneFrameDrawn` (false only when fullscreen and not multiPane) and `paneShowsAccent({ focused, zoneFocused, pulseEnabled, pulsing })` (same truth table as the existing border tests).
- [x] 2.2 In `paneFrameClass.ts`, change `p-2` to `px-2 pb-2 pt-4`. Extract `paneShowsAccent` and `paneFrameDrawn` as exports and make the class builder use them.

## 3. Pane wiring

- [x] 3.1 In `TerminalPane.tsx`, add the outer `relative h-full w-full` wrapper that keeps `data-pane-id` and `onMouseDown`. Render the label from `paneLabel({ text: session?.name ?? null, frameDrawn: paneFrameDrawn(multiPane, fullscreen), accent: paneShowsAccent({ focused, zoneFocused, pulseEnabled, pulsing }) })`. The label is `absolute top-0 left-3 ... leading-4 transition-colors duration-200` with `data-pane-label`, plus a unlayered `globals.css` rule (next to the panel-glow rules at `globals.css:785`) `:root[data-panel-glow="on"] [data-pane-label] { top: -1px; }` and holds `SessionIndicator size="xs"` and a delay-0 `Tooltip` whose trigger is the same render-prop span as `TopBar.tsx:589-591` with `{name}` as children: `<TooltipTrigger render={<span className="min-w-0 truncate" />}>{name}</TooltipTrigger>`. Add an optional `positionerClassName` prop to `TooltipContent` (positioner classes `cn("isolate z-50", positionerClassName)`) and pass `z-[70]` so the tooltip shows above the fullscreen container (never the children form, which renders a `<button>` and steals terminal focus). Render nothing when `visible` is false. English UI copy only; no new strings besides the session name.
- [x] 3.2 Add a short note on the pane legend to `docs/design.md` (section 3.10 or 3.6): dot plus name, 16px top padding, outer wrapper because the frame is `overflow-hidden`.

## 4. Verification

- [x] 4.0 In a fresh worktree run `pnpm --dir <worktree> install` first (no `node_modules` yet).
- [ ] 4.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change; confirm it still passes).
- [x] 4.2 `npx tsc --noEmit`
- [x] 4.3 `pnpm test`
- [x] 4.4 Comment audit: `git diff -U0 main | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'` shows no WHAT comments. No real machine paths in any changed file.
- [ ] 4.5 Walk (user, built app): the label shows on 1, 2 and 3 panes.
- [ ] 4.6 Walk (user, built app): moving the focus between panes moves the primary label (primary background, contrasting text); the other labels take the secondary background, the status dot stays visible on both tab colors (attention and error states included), and every label is centered on its top border.
- [ ] 4.7 Walk (user, built app): renaming a session updates its label.
- [ ] 4.8 Walk (user, built app): `Ctrl+Enter` with a single pane hides the label.
- [ ] 4.9 Walk (user, built app): a long session name truncates with an ellipsis, and hovering shows the full name in a tooltip.
- [ ] 4.10 Walk (user, built app): with pane 1 focused, click the label of pane 2. `focusedIndex` is 1 and what you type reaches `s2`.
- [ ] 4.11 Walk (user, built app): with the panel glow on, the focused pane shows no ring or border line behind its label, and the label looks right on 1, 2 and 3 panes, focused and unfocused.
- [ ] 4.12 Walk (user, built app): with two panes in fullscreen, hovering a truncated label shows the tooltip above the fullscreen container.
