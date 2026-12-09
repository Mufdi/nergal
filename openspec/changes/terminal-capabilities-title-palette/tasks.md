## 1. Backend palette

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/session_compat_tests.rs`, add cases for "Indexed color uses the theme palette", "Cube and grayscale are unchanged", "OSC 4 answers the drawn color", "No palette uses wezterm's default", and "Application palette keeps precedence". They fail until 1.2 and 1.3.
- [ ] 1.2 In `src-tauri/src/terminal/config.rs` add the ANSI cell, `shared_ansi`, `set_ansi` (reports whether the value changed), `with_theme`, and the indices 0-15 override in `color_palette()`; keep `set_colors` and `with_colors` signatures.
- [ ] 1.3 In `src-tauri/src/terminal/session.rs` remove the `palette` field and resolve colors from `self.terminal.palette()` once per `grid_snapshot`.
- [ ] 1.4 Test (Red): a Rust test for "Theme switch re-emits the grid" and "Unchanged palette does not re-emit" against a helper that applies a palette push to a differ list (the logic of the command extracted into a plain function so no Tauri state is needed).
- [ ] 1.5 Extend `set_terminal_default_colors` in `src-tauri/src/pty.rs` with `ansi: Option<[[u8;3];16]>`, state access, and invalidate plus wake of every live terminal on a real change; keep the registration in `src-tauri/src/lib.rs`.

## 2. Theme tokens and frontend sync

- [ ] 2.1 Test (Red): `src/components/terminal/ansiPalette.test.ts` for "Missing token falls back" (any of 16 empty or unparseable returns null; 16 valid returns 16 triples; `#fff` and `rgb()` forms parse).
- [ ] 2.2 Add `src/components/terminal/ansiPalette.ts` and `TERM_THEME.ansi` read in `refreshTermTheme` (`src/components/terminal/theme.ts`).
- [ ] 2.3 Pass the palette from `syncDefaultColors` in `src/components/terminal/terminalService.ts`.
- [ ] 2.4 Add the 16 `--terminal-ansi-N` tokens to the dark default block, `v1-light`, Dracula, Monokai and Tokyo Night in `src/styles/globals.css` (dark base values extracted from `ColorPalette::default()`; light values from the design).
- [ ] 2.5 Test (Red): `src/lib/themeTokens.test.ts` reads `src/styles/globals.css` as text and asserts the default block and `v1-light` each define all 16 tokens, and that no theme block defines a partial set (0 < n < 16), for "Custom theme inherits the base palette" and "Missing token falls back".

## 3. Program title on the pane label

- [ ] 3.1 Test (Red): extend `src/lib/paneLabelText.test.ts` for "Title never replaces the name", "Empty or equal title is hidden", "Title is sanitized and capped", and "Shell pane shows no title"; add `src/stores/terminalTitles.test.ts` for the no-op write on an equal title and the clear.
- [ ] 3.2 Add `programTitle` to `src/lib/paneLabelText.ts` and `src/stores/terminalTitles.ts`.
- [ ] 3.3 Feed the store from `applyUpdate` for session entries and clear it in `destroy` in `src/components/terminal/terminalService.ts`.
- [ ] 3.4 Screenshot check: pane label vs the `Pane session label` requirement (`src/components/terminal/TerminalPane.tsx`): secondary muted title after the name, name keeps priority, title truncates with its own tooltip.

## 4. Capabilities spec

- [ ] 4.1 After FRI-681 to FRI-685 are merged, re-check every status and every query answer of `specs/terminal-capabilities/spec.md` against the merged code and specs, run the automatable scenarios, and edit the delta spec where they differ. Cover at least: `?1003` and `?1015`, `OSC 1`, `OSC 12`, `OSC 52` read, the kitty keyboard `CSI ? u` answer, the notification routing text, the `tel` scheme, `TERM_PROGRAM`.
- [ ] 4.2 Reconcile the `Kitty keyboard protocol not advertised` requirement of `terminal-wezterm` with the keyboard requirement of the new spec so archive does not leave two contradictory statements.

## 5. Verification

- [ ] 5.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [ ] 5.2 `npx tsc --noEmit`
- [ ] 5.3 `pnpm test`
- [ ] 5.4 `openspec validate terminal-capabilities-title-palette` passes after the 4.1 edits.
- [ ] 5.5 Manual walk: switch between `v1-light`, Dracula and the default dark theme with `ls --color` and a git diff open in a session; the 16 colors change at once, including text already on screen. In a session run `printf '\e]2;Fix login\e\\'`; the label shows the session name then `Fix login` muted, and a long title truncates with a tooltip. Rename the session and confirm the title stays and the name changes.
- [ ] 5.6 Scan the change directory for machine-specific absolute paths (the global git-local-path-check hook does it on commit) and audit added code comments for WHY-only.
