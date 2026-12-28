# Plan: markdown-link-keyboard

## Decisions

- **One new key guard, installed before React renders**, as the toast guard is. Alternative: a branch in the global dispatcher. It loses: the dispatcher re-registers on state changes, so view handlers can run before it. `Escape` would then close a floating card.
- **The guard moves the focus itself.** Alternative: let `Tab` pass natively. It loses: native order also reaches buttons and fields of the panel, and link tabbing in WebKitGTK is unverified.
- **The view (the "home") is the nearest focusable ancestor of a marked block.** Alternative: remember the element that had the focus on entry. It loses: a mouse focus has no entry, and the memory goes stale.
- **The shared view memoizes its markdown renderer.** It is needed: element renderers are inline, so every parent render remounts the links. In a Linear issue, `ArrowDown` renders the parent. The focus would drop to `body`, and the arrows would stop.
- **No observer for removed content.** Alternative: watch the DOM and put the focus back. It loses: the removal drops the focus today too, and `Ctrl+{` recovers (see Non-goals of the proposal). The one removal that this change causes is handled where it happens (step 4).

```mermaid
flowchart TD
  K[keydown, window capture] --> R{repeated Enter}
  R -- handled press, or on a stop --> S[cancel and stop]
  R -- no --> G{leader pending, key capture, dialog, open popup, or Ctrl/Alt/Meta}
  G -- yes --> P[pass]
  G -- no --> T{key}
  T -- Tab --> N{next stop in the home}
  N -- found --> F[focus it, stop the event]
  N -- none --> P
  T -- Enter on a stop --> C[click once, keep focus, stop the event]
  T -- Escape inside a block --> H[focus home, stop the event]
  P --> D[dispatcher and view handlers, unchanged]
```

## Verified codebase facts (do not re-assume)

- `tabRoute` consumes `Tab` outside terminal, quake, text fields and marked containers (`src/hooks/tabRoute.ts:5-19`). The dispatcher then cancels it (`src/hooks/useKeyboardShortcuts.ts:158-168`).
- The dispatcher listener is re-added when its dependencies change (`src/hooks/useKeyboardShortcuts.ts:410-412`).
- The toast guard is installed before React (`src/main.tsx:21`). It stops all events from the toast region (`src/lib/toastKeyGuard.ts:87-88`).
- A floating card closes on `Escape` from a window capture listener (`src/components/floating/FloatingPanel.tsx:179-197`).
- Shared view: element renderers are inline (`src/components/plan/MarkdownView.tsx:123-207`). The placeholder is a button (`src/components/plan/MarkdownView.tsx:94-105`). Note links are anchors without `href` (`src/components/plan/MarkdownView.tsx:156-176`), so they are not focusable.
- External links open only from their click handler, which checks the scheme (`src/components/ui/ExternalMarkdownLink.tsx:16-25`).
- Annotatable view: the block container is `containerRef` (`src/components/plan/AnnotatableMarkdownView.tsx:113-118`). Its renderer is already memoized on `content` (`src/components/plan/AnnotatableMarkdownView.tsx:48`). Its note link has no `href` either (`src/components/plan/AnnotatableMarkdownView.tsx:105-120`).
- A native click listener starts a pinpoint annotation in annotation mode (`src/components/plan/AnnotatableMarkdownView.tsx:321-347`). Its `Enter` handler listens on window capture (`src/components/plan/AnnotatableMarkdownView.tsx:441-455`).
- The transcript has its own inline renderers (`src/components/session/TranscriptViewer.tsx:62-102`). Its parent renders it without a memo (`src/components/layout/RightPanel.tsx:464-467`), so a panel render remounts its links. Its scroll root is `src/components/session/TranscriptViewer.tsx:48`.
- Homes: the right panel card (`src/components/layout/RightPanel.tsx:198`), the file preview (`src/components/editor/MarkdownPreview.tsx:77-82`), the Linear tab and floating body (`src/components/linear/LinearTaskView.tsx:1508-1537`).
- The Linear click handler moves the focus to the body after any click (`src/components/linear/LinearTaskView.tsx:492-499`). The vault note does the same (`src/components/linear/LinearVaultNote.tsx:325-332`). Arrows render the Linear view again (`src/components/linear/LinearTaskView.tsx:477-482`).
- Linear pickers own `Enter` and `Escape` from a window capture listener, and their key listeners do not move the focus (`src/components/linear/LinearTaskView.tsx:762-795`, `src/components/linear/LinearTaskView.tsx:929-962`). Each open picker carries `data-floating-popup` (`src/components/linear/LinearTaskView.tsx:813`, `src/components/linear/LinearTaskView.tsx:985`).
- Each picker close moves the focus to the issue body (`src/components/linear/LinearTaskView.tsx:280-293`). That stays as it is.
- The vault note click listener is native. It moves the focus before the React `onClick` of the placeholder runs (`src/components/linear/LinearVaultNote.tsx:322-333`). Its `Enter` handler does not check `repeat` (`src/components/linear/LinearVaultNote.tsx:238-248`).
- Only the note tab navigates in place (`src/components/obsidian/ObsidianNoteView.tsx:88-108`, `src/components/obsidian/ObsidianNoteView.tsx:161`). It swaps the view for a loader when the path changes (`src/components/obsidian/ObsidianNoteView.tsx:155-162`).
- `Ctrl+{` focuses the panel when the DOM focus is outside it (`src/stores/shortcuts.ts:314-326`).
- Dialog content carries `data-slot="dialog-content"` (`src/components/ui/dialog.tsx:54`). The Settings `Tab` list has no links (`src/components/settings/SettingsPanel.tsx:2993-2994`).

## Execution order

1. New `src/lib/markdownLinkKeys.ts`: the attribute `data-markdown-view` and the guard. Install it in `src/main.tsx` after the toast guard.
   - Stops: `a[href]`, `a[role="link"]` and `button[data-markdown-placeholder]` inside a marked block, under one home.
   - Entry from a container: the target has `tabindex`, sits in a `[data-focus-zone]`, holds a marked block and is no text field. This excludes `body`.
   - From inside a block, the next stop is found by document position. So a loaded image, which is no stop, still has neighbours.
   - Pass untouched: leader pending, keymap capture, dialog content, a `[data-floating-popup]` inside the outermost `tabindex` ancestor of the target, and `Ctrl`, `Alt` or `Meta`. `Shift` passes for `Enter` and `Escape`.
   - `Enter` without `repeat`: record whether the guard handles it. If so, cancel it and call `click()` on the stop. Then refocus the stop only if the focus moved to an ancestor of it.
   - The guard never reads `href` and calls no open function. The click handler of the element decides.
   - `Enter` with `repeat`: cancel and stop it when the record says handled, or when the target is a stop. This check runs before all pass rules.
   - Risk: a key meant for another handler. Mitigation: act only on a positive match, and test the pass cases.
2. `src/components/plan/MarkdownView.tsx`: mark the root, give note links `tabIndex` 0, mark the placeholder.
   - Move `<Markdown>` into a memoized component, as `PlanMarkdown` is. The width wrapper stays outside, so the reading toggle does not remount.
   - A click with `detail` 0 (keyboard or script) puts the focus on a `tabindex="-1"` wrapper of the loaded image, once, when it appears. Do not test `document.activeElement` in `onClick`.
3. `src/components/plan/AnnotatableMarkdownView.tsx`: mark the container, give note links `tabIndex` 0. The annotation click handler ignores a click with `detail` 0 on a link. A mouse click keeps its behaviour.
4. `src/components/obsidian/ObsidianNoteView.tsx`: before a note link changes the path, move a focus that is inside the view to the nearest `tabindex` ancestor. This covers a mouse click too, which now focuses the note link.
5. `src/components/session/TranscriptViewer.tsx`: mark the scroll root, give note links `tabIndex` 0 and move the renderers to module scope.
6. `src/styles/globals.css`: `:focus` rule for links, buttons and the loaded-image wrapper inside a marked block, `box-shadow: inset 0 0 0 2px var(--ring)`, no outline. Follow the comment on `.nergal-focus-ring`.
7. `docs/patterns.md` (new section) and `docs/shortcuts.md` ("Mode-independent exceptions").

Edge cases with a settled answer:

- With the annotation toolbar open and the focus on a link, the first `Escape` returns to the view and the second closes the toolbar.
- `Space` keeps its view meaning. ClickUp is frozen and gets the behaviour only through the shared view.
