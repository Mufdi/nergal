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
`terminal-capabilities` holds one requirement per area, each with a status per capability and concrete query scenarios. It states the statuses the batch reaches. A task in Verification re-checks every status against the merged code before archive.
- Alternative: extend `terminal-wezterm`. That spec already has 40 requirements on behavior; a matrix inside it hides the overview. Rejected.
- Alternative: a docs page. Docs are not verifiable by `openspec validate` and drift silently. Rejected.
- Trade-off: the matrix duplicates facts that live in other requirements. The Verification task is the guard.

### D2: Title lives in a Jotai map fed from `applyUpdate`
A new atom `terminalTitlesAtom: Record<sessionId, string>` in `src/stores/terminalTitles.ts`. `applyUpdate` writes only when the title for that entry changed, and `destroy` removes the key. `TerminalPane` reads `titles[pane.sessionId]`. A pure helper `programTitle(raw, sessionName)` strips control characters, trims, caps at 200 characters, and returns `null` when empty or equal to the session name.
- Alternative: a callback registry like `setTerminalReadyListener` (`terminalService.ts:397`). Needs per-pane subscribe and cleanup; the atom gives it for free and any future surface can read it.
- Alternative: put the title in the differ-driven session store. The title is terminal state, not session state, and would persist across restarts if mixed with the session row. Rejected.

### D3: Title sits after the name as secondary text on the same label
The label keeps its tab shape. The name keeps priority (`shrink-0`, capped to 60% of the label width); the title takes the rest with `truncate`, `text-[10px]` and reduced opacity so it reads as secondary on both the primary and the secondary tab background. The title has its own tooltip that opens only when truncated, using the same overflow check as the name (`TerminalPane.tsx:172-178`).
- Alternative: replace the name with the title when set. Rejected by the request: a program title would hide the user's session name.
- Alternative: tooltip on the whole label. The name tooltip already exists; two targets give each its own full text.
- Alternative: second line under the label. The label is 16 px high by spec (`h-4`) and the frame top padding is fixed.
- Shell panes show no title. Their label is the fixed `Shell` and shells set noisy titles (`user@host: ~`).

### D4: Theme tokens carry the palette, with a dark base and a light base
`:root` (the dark default block) defines `--terminal-ansi-0` to `--terminal-ansi-15` equal to the wezterm default colors, so dark themes look as today. `:root[data-theme="v1-light"]` overrides all 16 with a light palette tuned for a white surface. `v9-dracula`, `v10-monokai` and `v11-tokyo-night` override with their published palettes. Every other theme inherits the dark base. Custom themes set `data-theme` to their base id (`applySnapshot`, `themes.ts:~510`), so they inherit with no new field.

Light base (index: value): 0 `#24292f`, 1 `#cf222e`, 2 `#116329`, 3 `#7d4e00`, 4 `#0550ae`, 5 `#8250df`, 6 `#1b7c83`, 7 `#6e7781`, 8 `#57606a`, 9 `#a40e26`, 10 `#1a7f37`, 11 `#9a6700`, 12 `#0969da`, 13 `#a475f9`, 14 `#3192aa`, 15 `#8c959f`.
- Alternative: derive ANSI colors from `--primary` and surface at runtime. Produces unreadable reds and greens; rejected.
- Alternative: add `ansi` to `ThemePreview` in `themes.ts`. TypeScript theme objects do not drive the canvas; the canvas reads CSS tokens (`theme.ts:20-33`). One source of truth is the CSS.

### D5: The palette travels with the default colors, and a change re-emits every grid
`set_terminal_default_colors(fg, bg, ansi)` takes an optional `[[u8;3];16]`. The frontend sends the palette only when all 16 tokens parse; otherwise it omits it. The backend stores it in a second shared cell beside the fg/bg cell, so `set_colors` and the tests that use it keep their signature. When the stored palette changes, the command invalidates every live differ and wakes every terminal, so rows re-emit with new resolved colors. An unchanged palette changes nothing.
- Alternative: resolve indexed colors in the canvas from the theme and send palette indices over IPC. Bigger payload change touching every cell and the kitty placeholder path; the backend already resolves RGBA. Rejected.
- Alternative: re-emit only on the next output. Static content (a finished build log) would keep old colors after a switch. Rejected.

### D6: Indexed colors resolve from the terminal's live palette
`grid_snapshot` reads `self.terminal.palette()` once per snapshot instead of the construction-time `self.palette` field, then passes it to `color_to_rgba`. `palette()` returns the application's forked palette when the program sent `OSC 4`, otherwise the config palette (wezterm `terminalstate/mod.rs:660`). Drawn colors and `OSC 4` answers then come from one source. The stored `palette` field goes away.
- Alternative: keep the field and refresh it on each push. It would miss application `OSC 4` changes, so drawn colors and query answers could disagree.
- Trade-off: one 256-entry palette clone per snapshot. About 4 KB at the 8 ms emission cadence; acceptable and measurable if it ever matters.
- Edge: a session whose app sent `OSC 4` stops following theme switches for the indices it forked. This matches the existing `OSC 10` and `OSC 11` precedence rule.

```mermaid
sequenceDiagram
    participant CSS as CSS tokens (data-theme)
    participant FE as terminalService.restyleTerminals
    participant BE as set_terminal_default_colors
    participant S as TerminalSession
    participant D as GridDiffer
    CSS->>FE: data-theme mutation
    FE->>FE: refreshTermTheme reads 16 tokens
    FE->>BE: fg, bg, ansi (all 16 parsed, else omitted)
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

## Migration Plan

No data migration. Old behavior is the fallback: no palette pushed means wezterm's default. Rollback is a revert.

## Open Questions

None blocking. Reversible defaults chosen: title after the name with a 60% name cap, no title on shell panes, three themes with own palettes.
