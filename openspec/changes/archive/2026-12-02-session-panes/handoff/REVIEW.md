# Review

## Frontend review

reviewer: frontend · reviewed_at: 2026-12-01 · verdict: PASS_WITH_NOTES

> Scope: static code review of `git diff main...HEAD -- src` (29 files, +2396 / -229) against `specs/**`, `design.md`, `docs/design.md`, `docs/patterns.md` and `CLAUDE.md`. No rendered app was available, so visual, focus and animation claims are code-level only. `tsc --noEmit` is clean. The library facts below come from `react-resizable-panels` 4.11.0 in `node_modules`.

### Diff scope

- Files changed: 29 (src) · LOC: +2396 / -229

### Pass 1 — Bugs

- [Important] `src/stores/pendingDeletes.ts:150` and `:181` — Undo of a delete with grace still runs `if (wasActive) set(activeSessionIdAtom, session.id)`. With two panes, deleting the focused session closes its pane and leaves one pane. The undo then writes the id through the derived atom, which replaces the session of the surviving pane. The other session loses its pane (its tab stays). The soft-close undo restores the pane at its old index, but the spec never covers delete undo, so the two paths now disagree. The workspace-delete undo at `:181` has the same flaw. → Reopen with `reopenPaneAction` using a pane index captured at delete time, as `softCloseSessionAction` does, or add a spec scenario that accepts replacement.

### Pass 2 — Security

- No findings. The diff adds no `dangerouslySetInnerHTML`, no new IPC surface and no secrets or local paths. `posixQuote` is reused for the `sudo rm -rf` hint card.

### Pass 3 — Compliance (vs specs, design.md, implementation.md, CLAUDE.md)

Verified as correct (no finding):

- Library plumbing: `Group` spreads `...rest` onto its root div, so `data-pane-row` reaches the DOM. `elementRef` is merged with the internal ref and `groupRef` binds `setLayout`/`getLayout`, so `useGroupRef` and `setRowEl` both work. `minSize` accepts a `"px"` string.
- One-pane parity with main: the wrapper keeps `data-focus-zone="terminal"` and the fullscreen classes. The frame classes `rounded-lg border-2 p-2 nergal-panel-focus overflow-hidden bg-terminal-surface` now live on the pane frame, not the wrapper, and the accent logic is identical. `min-h-0` compensates for `overflow-visible`, which no longer implies it. Fullscreen with one pane drops the border as in main. The extra DOM layers (Group, Panel) already exist in `Workspace`, which overrides their `overflow` to visible.
- Focus: `focusedCenterKey()` reads the layout at call time, so `mousedown` then `focusActive()` sees the new pane. Every `querySelector("[data-focus-zone='terminal'] textarea")` became `querySelectorAll` (`shortcuts.ts:231`, `Workspace.tsx:297`, `:337`). The halo uses border-color classes, not `:focus-visible`, so the WebKitGTK programmatic-focus quirk does not apply. The empty right-panel card gets `data-focus-zone`, `tabIndex={-1}` and `onMouseDown`, like the other two cards (`RightPanel.tsx:288`).
- Shortcuts use `event.code` names (`leader arrowleft/arrowright/i/u`). None collides with an existing leader key. `Ctrl+Tab` follows the spec rule (quake and panel zones first, terminal and sidebar replace the focused pane).
- `activeSessionIdAtom` writers: the only `null` writers are `pendingDeletes.ts:123`, `:226` and `git.ts:376`. All three are guarded for multi-pane.
- Comment audit: added comments explain why. No Spanish copy, no voseo, no absolute paths.

Findings:

- [Nit] `src/components/terminal/waitUntil.ts:17` — `refitNeeded` has no caller left outside `waitUntil.test.ts`. The spawn path now always calls `fit(entry)`, so the helper and its test describe removed behavior. → Delete the function and its `describe` block.
- [Nit] `src/components/terminal/terminalService.ts:181`, `:274`, `:295`, `:744` — The `center` branch of `hosts`, `setHost`, `hideAll` and `fitActive` has no caller now (`QuakeTerminal` passes `"quake"`). The `setHost` re-parent loop and the `"center"` defaults are dead and misleading next to `paneHosts`. → Drop the `center` defaults, or note why they stay. This also breaks the "no stub" rule in `CLAUDE.md` (complete implementations).
- [Nit] `src/components/terminal/TerminalManager.tsx:66` — `terminalService.cellCssWidth()` calls `measureFont`, which creates a canvas on every call. It runs on each render while 2+ panes are open: each `rowWidth` tick from the `ResizeObserver` during a panel drag, and each `focusZone` change. → Cache the width per `devicePixelRatio`, or compute it in an effect keyed on `rowWidth`.
- [Nit] `src/components/layout/TopBar.tsx:223` — The pane marker differs only by color (`primary` vs `muted-foreground` inset line). A user who cannot tell the two apart gets no cue for which tab is the focused pane (WCAG 1.4.1). The focused tab also carries `bg-secondary`, which softens the gap. → Add a non-color cue, for example a thicker line or `aria-current="true"` on the focused pane tab. Also move the `paneTabMarker` import (`TopBar.tsx:1`) below the React imports to match file order.
- [Nit] `src/stores/panes.ts:40` — The toast hard-codes "60 columns" while `MIN_PANE_COLS` in `paneLayout.ts` owns the number. Changing the constant will leave the copy wrong. → Interpolate `MIN_PANE_COLS`.

Not flagged but worth knowing: `TerminalPane` has no `aria-label` or `role="group"` naming its session. The canvas terminal is not screen-reader accessible today, so this matches the app's current level. `ResizableHandle` keeps `outline: none` as in `Workspace`, so a keyboard-focused separator shows no ring (pre-existing pattern).

### Harness entropy check

- Speculative abstractions? No. The pure helpers (`paneLayout`, `panesLayoutRule`, `paneVisibility`, `paneFrameClass`) are each used and tested.
- WHAT-comments? No.
- New deps without user confirm? No. `react-resizable-panels` is already a dependency.

### Walk-only checks (code review cannot confirm these)

| ID | What to check | Where |
|---|---|---|
| W1 | One pane looks and behaves like main: same border, padding, halo and pulse, fullscreen has no border | Desktop app, any session, `Ctrl+Enter` fullscreen toggle |
| W2 | `Ctrl+Space` then `i` opens a second pane at equal widths; the divider drags and stops at 60 columns | Desktop app, terminal zone, two open tabs |
| W3 | The focused pane's glow bleeds over the neighbor edge only slightly (outer shadow reaches about 34 px over an 8 px gap) | Two panes, panel glow setting on |
| W4 | `Alt+→` walks pane 1 to pane 2, then leaves to the right panel; `Alt+←` at pane 1 goes to the sidebar | Two panes, terminal zone |
| W5 | Typing right after `leader i` goes only to the new pane, never to the old one while the new terminal spawns | Two panes, new pane still spawning |
| W6 | Closing the focused pane with `leader u` moves focus to the left neighbor and the right panel keeps its state | Two panes, right panel open and closed |
| W7 | TopBar markers: focused tab shows the primary line, the other pane's tab the muted line; both survive the ask-pending blink | TopBar, two panes |
| W8 | A completed session shows an empty pane (spec: no terminal), not the previous output | Single pane, switch to a completed session |
| W9 | Delete a pane's session, then Undo in the toast: check the other pane keeps its session (finding above) | Two panes, delete with grace |
| W10 | Reading mode toggle refits every visible pane | Two panes, `leader f` |
| W11 | Inline images and GIFs paint in the unfocused pane and stop when the pane closes | Two panes, session with images |
| W12 | Empty right-panel card takes focus on `Alt+→` from the terminal and shows the border accent | Right panel with no tabs |

### Verdict

PASS_WITH_NOTES — The pane model, library usage, focus guards, image gating and one-pane parity hold up under code review. One Important finding (delete-undo replaces the surviving pane's session) needs a decision or a spec scenario before the walk. The five nits are dead code (`refitNeeded`, `center` defaults), a per-render canvas allocation, a color-only marker and a duplicated constant. W1 to W12 need the user's eyes.

## Adversarial review

reviewer: adversarial · reviewed_at: 2026-12-01 · verdict: PASS_WITH_NOTES

> Scope: `git diff main...HEAD` (44 files, +3726 / -231), the delta specs, `design.md`, `tasks.md`, `docs/patterns.md` and `CLAUDE.md`. Single-pane behavior was compared against `git show main:<path>`. Static review only; no app run. Findings that the frontend review already lists are not repeated: delete-undo replacement, `refitNeeded`, the `center` defaults of `setHost`/`hideAll`, and the per-render `measureFont` call.

### Diff scope

- Files changed: 44 · LOC: +3726 / -231 (src: 29 files)

### Pass 1 — Bugs

- [Important] `src/stores/panesLayoutRule.ts:8` and `src/components/layout/Workspace.tsx:173` — The preset rule lives in two places. `shouldApplyPreset({ sessionChanged: true, presetChanged: true, paneCount: 2 })` returns `true`. Those are the exact inputs of the scenario "Focusing a pane keeps the widths", where `s2` uses another preset. Only the early return at `Workspace.tsx:173` keeps the widths, and no test covers it. `panesLayoutRule.test.ts:20` tests only `presetChanged: false`, so it gives false confidence. A refactor that trusts the helper resizes every pane on each focus click. → Move the early return into `shouldApplyPreset` and add the case where both flags are true with 2 panes.

No other runtime defect found. Checked and correct: one emitter attach per session (`pending` guard plus one entry per key), the spawn landing by current assignment, the zero-size guard in `fit()` for a spawn that ends hidden, the blur of every pane input when the focused pane has no live terminal, the Tab route through `activeEntry`, the collapse carry in the same write as the layout, the three `null` writers, and the `data-pane-row` attribute reaching the DOM (`Group` spreads its rest props). Nothing in the backend sets a session to `completed` today, so the `clearPane` rule for completed sessions cannot regress the single-pane view.

### Pass 2 — Security

- No findings. No new IPC command, no secret, no local path, no HTML injection.

### Pass 3 — Compliance (vs specs, design.md, implementation.md, CLAUDE.md)

Spec drift that `openspec archive` would leave in the main specs:

- [Important] `openspec/specs/adaptive-layout/spec.md:79` — "Layout preset persisted per session" says a session switch restores the target session's preset. Its scenario "Session switch restores layout" expects the layout to change. With 2 or more panes a pane focus is a session switch and applies no preset (D12, `Workspace.tsx:173`). The change has no `adaptive-layout` delta, so the main spec will contradict `session-panes`. → Add a MODIFIED delta that scopes the restore to one pane.
- [Important] `openspec/specs/terminal-wezterm/spec.md:59` — "Canvas-based frontend renderer" says each region has its own host element and one active terminal. It also says region-less calls keep the single-terminal API. The `center` region now has one host per pane, and `show()` is gone (`terminalService.ts:377` `showInPane`). Only the `quake-terminal` copy of this rule is modified, so the two main specs will disagree. → Add a MODIFIED delta for this requirement in the `terminal-wezterm` delta spec.

Scenarios with no test and no walk step in `tasks.md` (implementation found for each):

- [Important] "A spawn ends at its pane's size" — implemented at `src/components/terminal/terminalService.ts:674`. No test, and no walk step names it. → Add a walk step to 9.8 or a service test with a stubbed host size.
- [Important] "Tab goes to the focused pane" — implemented at `terminalService.ts:342` and `:785`. `paneShortcuts.test.ts` mocks `terminalService`, so no test reaches `activeEntry`. No walk step presses Tab. → Add Tab to walk 9.6.
- [Important] "Focus moves between panes" and the sentence "every pane terminal SHALL report `terminal_focus` false" — implemented at `terminalService.ts:754` and `:954`. No test, and a walk cannot observe `terminal_focus`. → Add a service test that spies on the `terminal_focus` invoke.
- [Important] "A completed session clears its pane" — implemented at `src/components/terminal/TerminalPane.tsx:59`. No test, no walk step. → Add a walk step, or a test once a component test harness exists.
- [Important] terminal-wezterm "The animation stops when the terminal is hidden", new branch "closes its pane" — implemented at `terminalService.ts:347` (`setPaneHost(null)` hides the entry). No test; walk 9.11 checks only that the GIF keeps playing. → Extend walk 9.11: close the pane, reopen it, and expect frame 1.
- [Important] "Each pane renders and fits its own terminal", sentence "the card's Delete button SHALL take keyboard focus only in the focused pane" — implemented at `TerminalPane.tsx:98`. No scenario, test or walk step. → Add a walk step with a pending-delete session in the pane that is not focused.

Every other requirement and scenario of the five delta specs has a test or a walk step.

Docs: `docs/patterns.md` §1.3 and §1.6 match the code. `CLAUDE.md` needs no change. `docs/shortcuts.md` has no leader inventory, so it does not drift.

- [Nit] `src/stores/panes.ts:50` — `replaceFocusedPaneAction` has no caller. It only repeats `set(activeSessionIdAtom, id)`, which gives two ways to do one thing. → Delete it; FRI-640 can write the atom.
- [Nit] `src/lib/paneLayout.ts:14` — `PaneZone` copies the `FocusZone` union of `shortcuts.ts`. One concept has two names, and a new zone would update only one. → Export `FocusZone` from a type-only module and import it in both.
- [Nit] `src/lib/paneLayout.ts:198` — `setPaneSizes` returns a new layout even when every size is equal. Each `onLayoutChanged` call (mount, reset, drag end) then re-renders `TopBar` and every `paneLayoutAtom` reader. → Return the same layout when the sizes match.
- [Nit] `src/components/terminal/TerminalPane.tsx:84` — The show effect depends on `workspaces`, `launchModes` and `freshSessions`. Any change to them re-runs `showInPane` in every pane, and each run schedules a full `fit` and `paintAll`. With 1 pane this matches main; with N panes the cost is N full repaints. → Depend on the pane's own session fields, or skip `showInPane` when the key is already shown in this pane.
- [Nit] `openspec/changes/session-panes/handoff/REVIEW.md` (frontend walk table, row W10) — The row says `leader r` for the reading-mode toggle. The spec binds `leader f`. → Change W10 to `leader f` before the walk.

### Harness entropy check

- Speculative abstractions? One: `replaceFocusedPaneAction` (Nit above). WHAT-comments? No. New dependencies? No.

### Verdict

PASS_WITH_NOTES — No runtime defect found in the pane model, the focus routing or the single-pane path. The preset rule split is a real trap and needs one helper. Two main specs will contradict the change after archive, and six spec sentences lack a test or a walk step. Close those before the archive; they do not block the walk.
