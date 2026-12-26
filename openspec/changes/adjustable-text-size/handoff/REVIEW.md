---
type: review
feature: adjustable-text-size
reviewer: adversarial
reviewed_at: 2026-12-26T06:10:28-03:00
verdict: FAIL
---

# Review — adjustable-text-size

## Diff scope

- Base: `c14ab601`, uncommitted worktree. Files changed: 40 · LOC: +1566 / -49 (tests included)
- Method: code reading, plus a replay of the real `src/lib/configMerge.ts` for finding 1. No cargo, no test suite and no GUI were run. `handoff/evidence.md` was not read.

## Important

1. [Important] (Bugs) `src/stores/textSize.ts:60` — fast or held presses lose steps, and the size jumps back. Each press sets `configAtom` and sends its own `save_config`; every save returns as `config:changed` with the full disk config (`src-tauri/src/config.rs:681`, `src-tauri/src/lib.rs:859`). `mergeConfigChange` (`src/lib/configMerge.ts:35`) takes the disk value whenever it differs from the baseline, even when the local value is already newer. So the echo of 14 overwrites a local 15, and the next press starts from 14. Replayed against the real module, with two presses before the first echo: 13, 14, 15, echo gives 14, press gives 15, and so on; 4 presses end at 16 instead of 17, and the lower value is saved. Each jump back also refits every terminal and resizes the PTYs. Key repeat makes this likely, because a press refits all terminals synchronously before its save is sent. The reading flags use the same save pattern but are not stepped or held. Expectation broken: "step by 1" / "step by 10" and "A keyboard change SHALL save only the changed key at once". → Do not let the echo of an older own save replace a newer local value (for example, keep the pending value per key until its last save has echoed). Add a test with interleaved echoes. plan-covered: no
2. [Important] (Compliance) `src/hooks/useKeyboardShortcuts.ts:254` — the chords still act while the vault search modal is open. The guard looks only for `[data-slot="dialog-content"]`, but `src/components/search/VaultSearchModal.tsx:215` is a hand-built `role="dialog" aria-modal="true"` without that slot. With its input focused, rules 2 and 3 of `resolveSurface` (`src/stores/textSize.ts:38`) resize the covered fullscreen terminal or full view. After a click on a non-focusable part of the modal, focus is on the body and the last zone is resized, with no fullscreen needed. Expectation broken: "While a dialog or the command palette is open, the chords SHALL change nothing". The older shortcuts have the same gap, but this requirement is new. → Skip the size chords while an `[aria-modal="true"]` dialog is mounted; a plain `[role="dialog"]` check would also match the full views, which must keep the chords. plan-covered: no
3. [Important] (CSS / Compliance) `src/components/plan/DiffView.tsx:310` — the filler cell of a side-by-side diff keeps a fixed `h-[18px]` while the text lines now scale through `leading-[18px]`. The Git full diff view uses this layout (`src/components/zen/ZenMode.tsx:266`). At 150 % a one-sided row is 27 px high with an 18 px filler, which leaves an unshaded 9 px strip on every added or removed line. At 80 % the filler is taller than the text (18 px against 14.4 px), so one-sided rows are higher than the others. Expectation broken: "each diff line SHALL be 27px high instead of 18px". The guard test misses it because it matches only `text-[...]` and `leading-[18px]`. → Scale the filler height with the variable and add it to the guard. plan-covered: no

## Nits

4. [Nit] (Security / Bugs) `src-tauri/src/config.rs:266` — a hand-edited value that is not a `u16` (`-1`, `13.5`, `70000`) fails the parse of the whole config, so every setting falls back to its default (with a `.corrupt` backup) instead of this value being clamped. plan.md step 1 accepts this for a negative value, but the spec says a value outside the range applies as the nearest limit. → Lenient deserializer, or narrow the spec text.
5. [Nit] (Bugs) `src/components/terminal/terminalService.ts:592` — memory grows with the square of the size. `FontAtlas` allocates 128 x 128 cells (`src/components/terminal/fontAtlas.ts`), so by arithmetic a drawn atlas is about 8 MB at 13 px and about 50 MB at 32 px (pixel ratio 1), and about four times that at pixel ratio 2. A size step replaces the atlas of every terminal, hidden ones included. Not measured; WebKit may allocate undrawn canvases lazily. → Measure in the walk with several sessions at 32 px, or rebuild a hidden terminal's atlas when it is shown.
6. [Nit] (Bugs) `src/components/editor/textScaleMeasure.ts:9` — one animation frame is enough for a key press, but a change that arrives through `config:changed` (agent `settings.set`) renders `App` at normal priority, and the frame can run before the effect at `src/App.tsx:284` writes the variable. CodeMirror then measures the old size and keeps stale line positions until its next measure. → Write the variable in the same atom subscription, before asking for the measure.
7. [Nit] (Bugs) `src/components/git/ConflictsPanel.tsx:1210` — the connector shapes between conflict panes recompute only on scroll, resize or a parent render. A scale change does not resize `scrollDOM`, so they are right only if an unrelated render happens after CodeMirror has measured. → Schedule the strip on the scale atom too, after the measure.
8. [Nit] (CSS) `src/components/browser/BrowserFloating.tsx:108` — the floating browser's title bar is outside any `data-text-scope`, while its toolbar and the title bars of the detail cards are inside one. Its title does not scale, and the chords do nothing when that frame has focus. → Wrap it like the detail cards.

## Security pass

- `settings.set`: both keys are declared with bounds 8 to 32 and 80 to 160 (`src-tauri/src/ctl/commands/settable.rs:126`).
- `save_config` and a hand-edited file: the backend checks only the `u16` type. Both frontend atoms clamp on read (`src/stores/textSizeAtoms.ts:21`), and CSS and the terminal font size read only those atoms. Rust does not use the values.
- No unchecked value reaches CSS or a system call. No security finding beyond nit 4.

## Compliance

- Two sizes with limits: [x] `src/stores/textSizeAtoms.ts:16`, `src/stores/textSize.ts:22` — finding 1 breaks repeated steps.
- Chords act on the focused surface: [.] `src/stores/textSize.ts:31` — finding 2.
- Terminals refit: [x] `src/components/terminal/terminalService.ts:366` (all entries, closed quake included), `:906` (starting terminal), `src/components/terminal/TerminalManager.tsx:32` (pane minimum).
- Right panel scale: [.] `src/styles/globals.css:1295`, `src/App.tsx:284` — finding 3.
- Saved and settable: [.] `src/components/settings/SettingsPanel.tsx:2080`, `src/stores/textSize.ts:60`, `src-tauri/src/ctl/commands/settable.rs:126` — finding 1 can save a lower value.
- Text size shortcuts: [x] `src/stores/shortcuts.ts:1028`, `src/hooks/useKeyboardShortcuts.ts:329` and `:401`, `src/stores/textSize.ts:67`.
- Keymap overrides migration: [x] `src/lib/keymapMigration.ts:45`.
- Every requirement has an implementing location. The docs match the code.
- Not provable from code, left to the walk: `event.key` with Ctrl held in WebKitGTK, and clipping in rows with a fixed height at 160 %.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: none found in the production diff. New dependencies: none.

## Verdict

FAIL — three Important findings. Finding 1 loses steps when the chord is held, which is the normal way to use it. Finding 2 breaks an explicit SHALL. Finding 3 leaves a visible defect in the full diff view. Each fix is local; the surface order, the chord matching and the terminal refit paths hold up in the code.
