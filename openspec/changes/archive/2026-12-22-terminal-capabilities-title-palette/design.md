## Context

Two visible gaps and one missing document, built last in the FRI-678 batch.

- The program title is stored per terminal (`entry.title = update.title`, `terminalService.ts:1635`) and has no consumer. The pane label (`TerminalPane.tsx:137-185`, spec `session-panes` "Pane session label") shows the session name only.
- `NergalTerminalConfig::color_palette()` starts from `ColorPalette::default()` and overrides only foreground and background (`config.rs:50`, `:92-98`). `TerminalSession` resolves indexed cell colors from a palette snapshot taken at construction (`session.rs:144-148`, `:228`, `:1123`). No theme defines ANSI colors; `--terminal-surface` and `--terminal-foreground` are the only terminal tokens (`globals.css:90-91`).
- `set_terminal_default_colors(fg, bg)` stores colors in a process-wide cell and never touches a live grid (`pty.rs:3316`).

## Goals / Non-Goals

**Goals:**
- One spec that states what the terminal supports and answers, verifiable by scenario.
- The program title visible, secondary, never replacing the session name.
- The ANSI palette from the theme, consistent between drawn cells and `OSC 4` answers, live on theme switch.

**Non-Goals:**
- Hand-tuned palettes for every theme. Two base palettes plus three well-known overrides.
- A user-facing palette editor or custom-theme palette fields.
- Changing colors 16 to 255.
- Showing the title anywhere but the pane label (no tab, no window title bar).

## Decisions

### D1: The capability matrix is one new spec grouped by area
`terminal-capabilities` holds one requirement per area, each a table `Capability | Status | Evidence` plus a few concrete scenarios. The evidence column cites an existing test file, a test file of a sibling change of the batch, or a `code:` anchor where no test exists, so `supported` is verifiable without inventing new tests. The statuses follow the sibling plans as they stand: kitty keyboard is `partial` (no key release, no modifier-only keys, no Caps Lock bit), OSC 99 is `partial` (basic form), BEL is `partial` (sidebar glow, no notification, no sound), the three key hacks apply only while kitty keys are not active, and Claude Code agent-terminal toasts are dropped by routing. A task re-checks every row and runs `test -f` over every cited path before archive.
- Alternative: extend `terminal-wezterm`. That spec already has 40 requirements on behavior; a matrix inside it hides the overview. Rejected.
- Alternative: a docs page. Docs are not verifiable by `openspec validate` and drift silently. Rejected.
- Trade-off: the matrix duplicates facts that live in other requirements. The Verification task is the guard.

### D2: Title lives in a per-owner Jotai atom fed from `applyUpdate`
`src/stores/terminalTitles.ts` holds `terminalTitlesAtom: Record<sessionId, string>` and a per-session derived atom `terminalTitleAtomFor(sessionId)` built with `selectAtom` and memoized in a module-level `Map<sessionId, Atom>` (a `selectAtom` created per render is a new atom per render, which resets the subscription and can loop), so a pane re-renders only when its own title changes (a spinner glyph that rotates in an agent title re-renders one pane, not all). `applyUpdate` writes only when the entry's title changed. Only the agent entry feeds it: a pure `programTitleTarget(entryKey)` returns the key when it has no `::`, and `null` for an auxiliary shell (`<session>::<shell>`) and a free shell (`free::<id>`), whose keys are built at `terminalService.ts:94` and `:566`. The agent key is `entry.sessionId` (`Entry` has no `key` field, `terminalService.ts:98-101`). `destroy` clears the key and deletes that session's entry from the memo map, so the factory does not keep closed sessions; `dropShellEntry` does not touch it because shell entries never set one. The snapshot title is wezterm's `get_title()`, which returns the `OSC 1` icon title ahead of the window title (`OSC 0` clears it), so that is what the label shows (spec scenario "Icon title wins until cleared").

A pure `paneLabelParts(pane, sessionName, rawTitle) -> { name: string | null; title: string | null }` returns the label parts and applies `programTitle(raw, sessionName)`: strip control characters (C0, DEL, C1) and the bidi controls U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069, trim, cap at 200 code points with `Array.from`, return `null` when empty or equal to the session name. A shell pane gets no title.
- Alternative: a callback registry like `setTerminalReadyListener` (`terminalService.ts:397`). Needs per-pane subscribe and cleanup; the atom gives it for free.
- Alternative: one shared `Record` atom read whole by every pane. Re-renders every pane on every title change; rejected for the per-owner derived atom.
- Alternative: put the title in the differ-driven session store. The title is terminal state, not session state; rejected.
- Alternative: cap with `string.length`. Counts UTF-16 units and can split a surrogate pair; rejected for `Array.from`.

### D3: Title sits after the name as secondary text on the same label
The label keeps its tab shape and fits its content (`max-w-[calc(100%-1.5rem)]`, `TerminalPane.tsx:156-160`). Priority is strict, not weighted: flexbox spreads overflow in proportion to `flex-shrink` times `flex-basis` over every item above its minimum, so a heavy shrink weight on the title still takes a fraction of a pixel from the name and `text-overflow` would then clip the last glyph. The name span is `ml-1.5 min-w-0 truncate` (shrink 1; the `ml-1.5` is the separator from the status dot and replaces the row `gap-1.5`, which is removed so no gap survives next to a zero-width title). The title is a wrapper `min-w-0 flex-[1_1_0px] overflow-hidden` holding an inner `ml-1.5 block truncate text-[10px] opacity-70` span. With a flex-basis of 0 the wrapper has nothing to give back in the shrink pass, so it only takes positive free space: when the name fits with room to spare the title gets the rest, and when the name alone is as wide as the label the title is 0 wide and its inner margin is clipped, so the name truncates by itself with an ellipsis inside the label. A name that fits is never cut because of the title. There is no percentage cap: `max-w-[60%]` resolves against the already fitted label width and would cut `feature-login-refactor` next to a short `vim`. The title has its own tooltip that opens only when truncated, with the same overflow check as the name (`TerminalPane.tsx:172-178`).
- Alternative: replace the name with the title when set. Rejected by the request: a program title would hide the user's session name.
- Alternative: a very large `flex-shrink` on the title with the name at `shrink:1`. Proportional to basis, so the name still loses a fraction of a pixel; rejected for the zero basis.
- Alternative: name `shrink-0 max-w-full`. `max-w-full` is the label content box, but the dot sits beside the name, so a name wider than the label overflows the tab by the dot width; rejected.
- Alternative: a 60% cap on the name. Truncates names that fit; rejected.
- Alternative: tooltip on the whole label. Two targets give each its own full text.
- Alternative: second line under the label. The label is 16 px high by spec (`h-4`).
- Shell panes show no title. Their label is the fixed `Shell` and shells set noisy titles (`user@host: ~`).
- The overflow behavior is checked by screenshot (task 3.5); the pure `paneLabelParts` has the automated tests.

### D4: Theme tokens carry the palette, with a dark base and a light base
`:root` (the dark default block) defines `--terminal-ansi-0` to `--terminal-ansi-15` equal to the wezterm default colors, so dark themes look as today. `:root[data-theme="v1-light"]` overrides all 16 with a light palette tuned for a white surface. `v9-dracula`, `v10-monokai` and `v11-tokyo-night` override with the palettes listed below. Every other theme inherits the dark base. Custom themes set `data-theme` to their base id (`applySnapshot`, `themes.ts:~510`), so they inherit with no new field.

Light base (index: value): 0 `#24292f`, 1 `#cf222e`, 2 `#116329`, 3 `#7d4e00`, 4 `#0550ae`, 5 `#8250df`, 6 `#1b7c83`, 7 `#6e7781`, 8 `#57606a`, 9 `#a40e26`, 10 `#1a7f37`, 11 `#9a6700`, 12 `#0969da`, 13 `#a475f9`, 14 `#3192aa`, 15 `#8c959f`.
Dracula (official ANSI): 0 `#21222c`, 1 `#ff5555`, 2 `#50fa7b`, 3 `#f1fa8c`, 4 `#bd93f9`, 5 `#ff79c6`, 6 `#8be9fd`, 7 `#f8f8f2`, 8 `#6272a4`, 9 `#ff6e6e`, 10 `#69ff94`, 11 `#ffffa5`, 12 `#d6acff`, 13 `#ff92df`, 14 `#a4ffff`, 15 `#ffffff`.
Monokai (base16 Monokai, which has no single canonical terminal palette): 0 `#272822`, 1 `#f92672`, 2 `#a6e22e`, 3 `#f4bf75`, 4 `#66d9ef`, 5 `#ae81ff`, 6 `#a1efe4`, 7 `#f8f8f2`, 8 `#75715e`, 9 `#f92672`, 10 `#a6e22e`, 11 `#f4bf75`, 12 `#66d9ef`, 13 `#ae81ff`, 14 `#a1efe4`, 15 `#f9f8f5`.
Tokyo Night (night variant): 0 `#15161e`, 1 `#f7768e`, 2 `#9ece6a`, 3 `#e0af68`, 4 `#7aa2f7`, 5 `#bb9af7`, 6 `#7dcfff`, 7 `#a9b1d6`, 8 `#414868`, 9 `#f7768e`, 10 `#9ece6a`, 11 `#e0af68`, 12 `#7aa2f7`, 13 `#bb9af7`, 14 `#7dcfff`, 15 `#c0caf5`.
Custom themes keep `data-theme` at their base id: `applyTheme` sets `snapshot.base` and `applySnapshot` writes `root.dataset.theme` (`themes.ts:490-516`). A pure `resolveThemeSnapshot(themeId, customs)` extracted from `applyTheme` lets a test assert that a custom theme with base `v1-light` resolves to base `v1-light`.
- Alternative: derive ANSI colors from `--primary` and surface at runtime. Produces unreadable reds and greens; rejected.
- Alternative: add `ansi` to `ThemePreview` in `themes.ts`. TypeScript theme objects do not drive the canvas; the canvas reads CSS tokens (`theme.ts:20-33`). One source of truth is the CSS.

### D5: The palette travels with the default colors, and a change re-emits every grid
`set_terminal_default_colors(fg, bg, ansi)` takes `ansi: Option<[[u8;3];16]>` and the frontend sends it on every push (a push happens only when fg/bg parse, as today; with unparseable fg/bg nothing is invoked and the backend keeps its state): the palette when all 16 tokens parse, `null` otherwise. `null` clears the stored slot, so the terminal returns to wezterm's default 16 colors (one semantics, no "keep the previous palette" case). The backend stores it in a second shared cell beside the fg/bg cell, so `set_colors` and the tests that use it keep their signature. When the stored value changes, the command invalidates every live differ and wakes every terminal, so rows re-emit with the new resolved colors. An unchanged value changes nothing.

The command stays a plain synchronous `#[tauri::command]`. Its first half runs inline on the main thread, in the order the invokes arrive: it stores fg/bg and the ANSI slot (`set_colors`, `set_ansi`) and returns whether the ANSI slot changed (fg/bg are not part of the decision: default-colored cells carry no resolved color, so an fg/bg change needs no re-emit). It does not take `instances`, so it cannot block. An `async` command would run each invoke as its own task on the multi-thread runtime, so two pushes at startup (the module-load push with the default dark palette at `terminalService.ts:233-234`, then the push after `applyCachedTheme()` sets `data-theme`, `main.tsx:18`) could apply in reverse order and leave a light-theme user on the dark palette until the next theme change, or mix fg/bg of one theme with the ANSI colors of another. The second half runs only when `store_theme_palette` returned true: the command takes `app: tauri::AppHandle` (a `'static` closure cannot capture `State<'_, PtyManager>`, and `instances` is a plain `Mutex` inside `PtyManager`, `pty.rs:142`), and the closure passed to `tauri::async_runtime::spawn_blocking` calls `app.try_state::<PtyManager>()` (the pattern at `pty.rs:1442` and `:3046`), collects the differ and wake handles under the `instances` lock, releases it, then invalidates and wakes each. That half reads the stored cell, so it never needs ordering: a late invalidation only re-emits from the current colors. Writers hold `instances` during a blocking `write_all` (`pty.rs:333-334`); that is why this half is off the main thread.

Two pure helpers keep the logic testable without Tauri state: `store_theme_palette(cell: &AnsiCell, ansi: Option<[[u8;3];16]>) -> bool` (true when the slot changed, including `Some` to `None`) and `invalidate_all(differs: &[...])`. Every Rust test builds sessions with `NergalTerminalConfig::with_theme(private_colors, private_ansi)`, never the process-wide statics, so tests that assume the default red (`session.rs`) cannot race.
- Alternative: resolve indexed colors in the canvas from the theme and send palette indices over IPC. Bigger payload change touching every cell and the kitty placeholder path; the backend already resolves RGBA. Rejected.
- Alternative: re-emit only on the next output. Static content (a finished build log) would keep old colors after a switch. Rejected.

### D6: Indexed colors resolve from the terminal's live palette
`grid_snapshot` reads `self.terminal.palette()` once per snapshot instead of the construction-time `self.palette` field, then passes it to `color_to_rgba`. `palette()` returns the application's forked palette when the program set any palette color, otherwise `config.color_palette()` (wezterm `terminalstate/mod.rs:660`). Drawn colors and `OSC 4` answers then come from one source. The stored `palette` field goes away.
- **Behavior change, declared in the proposal.** Today `self.palette` is a copy taken at construction, so an application's `OSC 4` changes the query answers but not the drawn cells. After this change it changes the drawn cells too. Base16-shell or pywal scripts in an rc file will now recolor the terminal.
- **The fork freezes the whole palette.** Any set of `OSC 4`, `OSC 10`, `OSC 11`, `OSC 12`, `OSC 17` or `OSC 19` calls `palette_mut()` (`performer.rs:940`, `:985`; `mod.rs:670-675`), which forks the entire palette, not only the touched index. From then on that session ignores theme pushes for the 16 indices and for foreground and background. The fork is dropped only when it equals the configured palette again (`implicit_palette_reset_if_same_as_configured`), which cannot happen after a theme switch, so an app that set `OSC 12` and reset it with `OSC 112` keeps the old theme for the life of the session.
- Alternative: reconcile at push time, rewriting fork entries that still equal the previous configured palette through the public `palette_mut()`. Keeps themes live for sessions that only touched one color, but needs the previous configured palette per session and rewrites application state. Rejected for now; the walk and the spec scenario "Any palette set freezes the whole palette" record the limit, and reconcile can follow if the limit bites.
- Alternative: keep the construction-time field. Drawn colors and query answers could disagree; rejected.
- Trade-off: one 256-entry palette clone per snapshot, about 4 KB at the 8 ms emission cadence; acceptable.

```mermaid
sequenceDiagram
    participant CSS as CSS tokens (data-theme)
    participant FE as terminalService.restyleTerminals
    participant BE as set_terminal_default_colors
    participant S as TerminalSession
    participant D as GridDiffer
    CSS->>FE: data-theme mutation
    FE->>FE: refreshTermTheme overwrites the 16 tokens (empty when missing)
    FE->>BE: fg, bg, ansi (the 16 colors, or null)
    BE->>BE: store palette, compare with previous
    alt palette changed
        BE->>D: invalidate every live differ
        BE->>S: wake
        S->>D: grid_snapshot resolves with terminal.palette()
        D-->>FE: full grid-update
    else unchanged
        BE-->>FE: nothing
    end
```

## Risks / Trade-offs

- [The matrix drifts from the code] -> Verification task re-checks each status against merged code; scenarios are test-shaped.
- [Statuses written ahead of the other changes are wrong if a change narrows its scope] -> built last; the re-check task edits the spec, not the code.
- [Light palette index 7 and 15 have low contrast on white] -> they follow the GitHub light scheme; manual walk checks `ls --color` and a diff.
- [Re-emit storm: the restyle observer fires `syncDefaultColors` on any theme attribute change] -> the backend compares the palette and acts only on a real change.
- [Title flicker: programs that update the title many times a second] -> the atom write is skipped when the value is equal; React renders once per distinct title.
- [A hidden title leaks terminal escape content] -> control characters are stripped and length capped before render; React escapes text.

- [Title spinner re-renders panes] -> per-owner derived atom (D2).
- [Palette push blocks the UI behind a full PTY] -> store inline on the main thread, invalidate in `spawn_blocking` with handles collected under the lock (D5).
- [Two pushes at startup apply out of order] -> the command is synchronous, so the store happens in arrival order (D5).
- [Rust tests race on the shared ANSI static] -> helpers take the cell as a parameter; tests use private cells (D5).

## Migration Plan

No data migration. Old behavior is the fallback: no palette pushed means wezterm's default. Rollback is a revert.

## Open Questions

None blocking. Reversible defaults chosen: title after the name that yields width before the name, no title on shell panes, three themes with own palettes.
