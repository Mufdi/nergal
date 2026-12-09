Linear: FRI-680

## Why

Nobody can say what the Nergal terminal supports. The answers live in code, in wezterm-term, and in one inventory note. Two visible gaps also remain: the program window title (OSC 0 and 2) reaches the frontend and is never shown, and the 16 ANSI colors ignore the active theme, so a light theme gets a dark-theme palette.

## What Changes

- A new spec `terminal-capabilities` lists every terminal capability by area with a status (supported, partial, not supported) and the answer Nergal gives to each query. It states the statuses the FRI-678 batch reaches, so this change is built last and re-verified before archive.
- The program title shows next to the session name on the pane label, as muted secondary text. It truncates and shows in full in a tooltip. It never replaces the session name.
- The 16 ANSI colors come from 16 theme tokens, `--terminal-ansi-0` to `--terminal-ansi-15`. A dark base palette equal to today's colors and a light base palette cover every theme. A theme can override them. Custom themes inherit their base theme's tokens.
- The frontend pushes the palette to the backend with the default colors. The backend answers `OSC 4` queries from it, resolves indexed cell colors from it, and re-emits every grid when it changes. Colors 16 to 255 stay the standard cube and grayscale.

## Capabilities

### New Capabilities
- `terminal-capabilities`: the capability matrix of the terminal, grouped by area, with statuses and query answers.

### Modified Capabilities
- `session-panes`: MODIFIED `Pane session label` (secondary program title with tooltip).
- `terminal-wezterm`: ADDED `The ANSI palette follows the theme`.

## Impact

- Rust: `src-tauri/src/terminal/config.rs` (ANSI slot, palette), `session.rs` (resolve indexed colors from the live palette), `src-tauri/src/pty.rs` (`set_terminal_default_colors` takes the palette and re-emits).
- TS: `src/styles/globals.css` (tokens), `src/components/terminal/theme.ts`, `terminalService.ts` (sync, title store feed), new `src/stores/terminalTitles.ts`, `src/lib/paneLabelText.ts`, `src/components/terminal/TerminalPane.tsx`.
- Built last in the batch. Shares `session.rs`, `types.rs` and `terminalService.ts` with the other terminal changes (see Builder coordination in `implementation.md`).
- No new dependency, no migration, no config key.
