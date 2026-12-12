## 1. Backend palette

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/session_compat_tests.rs`, add cases for "Indexed color uses the theme palette", "Cube and grayscale are unchanged", "OSC 4 answers the drawn color", "No palette uses wezterm's default", "Application palette keeps precedence", "An application color changes the drawn cells" and "Any palette set freezes the whole palette", all through `NergalTerminalConfig::with_theme` with private cells. They fail until 1.2 and 1.3.
- [ ] 1.2 In `src-tauri/src/terminal/config.rs` add the ANSI cell, `shared_ansi`, `set_ansi` (reports whether the value changed), `with_theme`, and the indices 0-15 override in `color_palette()`; keep `set_colors` and `with_colors` signatures.
- [ ] 1.3 In `src-tauri/src/terminal/session.rs` remove the `palette` field and resolve colors from `self.terminal.palette()` once per `grid_snapshot`.
- [ ] 1.4 Test (Red): a Rust test for "Theme switch re-emits the grid" and "Unchanged palette does not re-emit" against a helper that applies a palette push to a differ list (the logic of the command extracted into a plain function so no Tauri state is needed).
- [ ] 1.5 Make `set_terminal_default_colors` in `src-tauri/src/pty.rs` a `#[tauri::command(async)]` with `ansi: Option<[[u8;3];16]>` (`None` clears the slot), state access, and invalidate plus wake of every live terminal on a real change, handles collected under the `instances` lock; the logic is the pure `apply_theme_palette(cell, ansi, differs)`; keep the registration in `src-tauri/src/lib.rs`.

## 2. Theme tokens and frontend sync

- [ ] 2.1 Test (Red): `src/components/terminal/ansiPalette.test.ts` for "Missing token falls back" (the frontend sends `null` when any of 16 is empty or unparseable; 16 valid returns 16 triples; `#fff` and `rgb()` forms parse).
- [ ] 2.2 Add `src/components/terminal/ansiPalette.ts` and `TERM_THEME.ansi` read in `refreshTermTheme` (`src/components/terminal/theme.ts`).
- [ ] 2.3 Always pass the palette (or `null`) from `syncDefaultColors` in `src/components/terminal/terminalService.ts`.
- [ ] 2.4 Add the 16 `--terminal-ansi-N` tokens to the dark default block, `v1-light`, Dracula, Monokai and Tokyo Night in `src/styles/globals.css` (dark base values extracted from `ColorPalette::default()`; every other palette from the values listed in design D4).
- [ ] 2.5 Test (Red): `src/lib/themeTokens.test.ts` reads `src/styles/globals.css` as text, merges every block with the same `data-theme` selector (`v5-raycast` has two, at `globals.css:223` and `:257`), and asserts the default block and `v1-light` each define all 16 tokens and no theme block defines a partial set (0 < n < 16); and asserts `resolveThemeSnapshot("custom-1", [{base_id: "v1-light", ...}]).base` is `v1-light` (the scenario "Custom theme inherits the base palette").
- [ ] 2.6 Extract `resolveThemeSnapshot` from `applyTheme` in `src/lib/themes.ts`.

## 3. Program title on the pane label

- [ ] 3.1 Test (Red): extend `src/lib/paneLabelText.test.ts` for `paneLabelParts` and `programTitle`: "Program title shows after the name", "Title never replaces the name", "Empty or equal title is hidden", "Title is sanitized and capped" (controls and U+202E removed, 200 code points), "A title of emoji is not split", "Icon title wins until cleared" (given the reported title string), "Shell pane shows no title". Add `src/stores/terminalTitles.test.ts`: `programTitleTarget("S1")` is `"S1"`, `"S1::x1"` and `"free::x9"` are `null`; `setTerminalTitle` with an equal value does not change the atom; `clearTerminalTitle` removes the key; the per-owner derived atom of `S2` does not change when the title of `S1` changes.
- [ ] 3.2 Add `programTitle`, `paneLabelParts` and `src/stores/terminalTitles.ts`.
- [ ] 3.3 Feed the store from `applyUpdate` through `programTitleTarget` and clear it in `destroy` in `src/components/terminal/terminalService.ts`.
- [ ] 3.4 Render the secondary title in `src/components/terminal/TerminalPane.tsx` with its own tooltip and the shrink weights of design D3.
- [ ] 3.5 Screenshot check: pane label vs the `Pane session label` requirement: muted title after the name, "A fitting name is never truncated by the title" (`feature-login-refactor` plus `vim`), "Long title truncates before the name", and a name wider than the label hides the title.

## 4. Capabilities spec

- [ ] 4.1 After FRI-681 to FRI-685 are merged, check the evidence of `specs/terminal-capabilities/spec.md`: run `test -f` over every test path and every `code:` path cited in an `Evidence` cell (the unbuilt siblings' test files must exist by then), read each row's `Status` against the merged code and the merged specs of the siblings, and edit the delta spec where they differ. No new duplicate tests are written for this spec. Rows to read with care: kitty keyboard limits, `OSC 99` basic form, BEL glow only, the three key hacks only while kitty keys are not active, Claude Code agent-terminal toast routing, `OSC 52` read, `?1002`, `?1003`, `?1015`, `?1016`, `OSC 1`, `TERM_PROGRAM`.
- [ ] 4.2 Reconcile the `Kitty keyboard protocol not advertised` requirement of `terminal-wezterm` (renamed by `terminal-kitty-keyboard`) with the keyboard requirement of the new spec so archive does not leave two contradictory statements.

## 5. Verification

- [ ] 5.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [ ] 5.2 `npx tsc --noEmit`
- [ ] 5.3 `pnpm test`
- [ ] 5.4 `openspec validate terminal-capabilities-title-palette` passes after the 4.1 edits.
- [ ] 5.5 Manual walk: switch between `v1-light`, Dracula and the default dark theme with `ls --color` and a git diff open in a session; the 16 colors change at once, including text already on screen. In a session run `printf '\e]2;Fix login\e\\'`; the label shows the session name then `Fix login` muted, and a long title truncates with a tooltip. Rename the session and confirm the title stays and the name changes. Run `printf '\e]4;1;rgb:11/22/33\e\\'` and then `printf '\e[31mx\e[0m'`: the `x` draws with the app color; switch themes and confirm that session keeps its palette (known limit).
- [ ] 5.6 Scan the change directory for machine-specific absolute paths (the global git-local-path-check hook does it on commit) and audit added code comments for WHY-only.
