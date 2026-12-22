## 1. Backend palette

- [x] 1.1 Test (Red): in `src-tauri/src/terminal/session_compat_tests.rs`, add cases for "Indexed color uses the theme palette", "Cube and grayscale are unchanged", "OSC 4 answers the drawn color", "No palette uses wezterm's default", "Application palette keeps precedence", "An application color changes the drawn cells" and "Any palette set freezes the whole palette", all through `NergalTerminalConfig::with_theme` with private cells. They fail until 1.2 and 1.3.
- [x] 1.1b Test (Red): in `src-tauri/src/terminal/config.rs` tests, `Arc::ptr_eq(NergalTerminalConfig::new().ansi_cell(), &shared_ansi())` and the same for `colors_cell` and `shared_colors()`; it never writes the statics. It fails until `new()` is wired, and a `with_colors`-only implementation would leave production sessions on a private cell.
- [x] 1.2 In `src-tauri/src/terminal/config.rs` add the ANSI cell, `shared_ansi`, `set_ansi` (reports whether the value changed), `with_theme`, and the indices 0-15 override in `color_palette()`; make `NergalTerminalConfig::new()` call `with_theme(shared_colors(), shared_ansi())`, make `with_colors` delegate with a private empty ANSI cell, and add `#[cfg(test)]` accessors `ansi_cell` and `colors_cell`; keep `set_colors` and `with_colors` signatures.
- [x] 1.3 In `src-tauri/src/terminal/session.rs` remove the `palette` field and resolve colors from `self.terminal.palette()` once per `grid_snapshot`.
- [x] 1.4 Test (Red): a Rust test for "Theme switch re-emits the grid" and "Unchanged palette does not re-emit" against `store_theme_palette` and `invalidate_all` (the logic of the command extracted into plain functions so no Tauri state is needed), including the `Some(palette)` to `None` case ("Missing token falls back": the helper returns true and the next snapshot resolves index 1 to `ColorPalette::default()` index 1) and the unchanged `None` to `None` case returning false.
- [x] 1.5 Make `set_terminal_default_colors` in `src-tauri/src/pty.rs` a plain synchronous `#[tauri::command]` taking `app: tauri::AppHandle` (so startup pushes apply in arrival order and the blocking closure is `'static`) with `ansi: Option<[[u8;3];16]>` (`None` clears the slot): store inline with `store_theme_palette`, then, only when `store_theme_palette` returned true, `spawn_blocking` a closure that calls `app.try_state::<PtyManager>()`, collects the handles under the `instances` lock, releases it, and calls `invalidate_all` (an fg/bg-only change invalidates nothing); keep the registration in `src-tauri/src/lib.rs`.

## 2. Theme tokens and frontend sync

- [x] 2.1 Test (Red): `src/components/terminal/ansiPalette.test.ts` for "Missing token falls back" (the frontend sends `null` when any of 16 is empty or unparseable; 16 valid returns 16 triples; `#fff` and `rgb()` forms parse).
- [x] 2.1b Test (Red): extend `src/components/terminal/ansiPalette.test.ts`: `readAnsiTokens` with a getter that returns `""` for token 5 gives 16 entries with `""` at index 5 (not the previous theme's value), and `readAnsiPalette` of that result is `null`.
- [x] 2.2 Add `src/components/terminal/ansiPalette.ts` and `TERM_THEME.ansi` in `refreshTermTheme` (`src/components/terminal/theme.ts`) through a pure `readAnsiTokens(get)` that overwrites all 16 entries (empty string when a token is missing) instead of keeping the previous value.
- [x] 2.3 Always pass the palette (or `null`) from `syncDefaultColors` in `src/components/terminal/terminalService.ts`.
- [x] 2.4 Add the 16 `--terminal-ansi-N` tokens to the dark default block, `v1-light`, Dracula, Monokai and Tokyo Night in `src/styles/globals.css` (dark base values extracted from `ColorPalette::default()`; every other palette from the values listed in design D4).
- [x] 2.5 Test (Red): `src/lib/themeTokens.test.ts` reads `src/styles/globals.css` as text, merges every block whose selector matches exactly `^:root\[data-theme="([^"]+)"\]\s*\{` at the start of a line (`v5-raycast` has two, at `globals.css:223` and `:257`; compound selectors such as `:root[data-theme="v1-light"] .annotatable-plan mark` are ignored), and asserts the default block and `v1-light` each define all 16 tokens and no theme block defines a partial set (0 < n < 16); and asserts `resolveThemeSnapshot("custom-1", [{base_id: "v1-light", ...}]).base` is `v1-light` (the scenario "Custom theme inherits the base palette").
- [x] 2.6 Extract `resolveThemeSnapshot` from `applyTheme` in `src/lib/themes.ts`.

## 3. Program title on the pane label

- [x] 3.1 Test (Red): extend `src/lib/paneLabelText.test.ts` for `paneLabelParts` and `programTitle`: "Program title shows after the name", "Title never replaces the name", "Empty or equal title is hidden", "Title is sanitized and capped" (controls, U+061C and U+202E removed, 200 code points), "A title of emoji is not split", "Shell pane shows no title". Add `src/stores/terminalTitles.test.ts`: `programTitleTarget("S1")` is `"S1"`, `"S1::x1"` and `"free::x9"` are `null`; `setTerminalTitle` with an equal value does not change the atom; `clearTerminalTitle` removes the key and the memoized atom; `terminalTitleAtomFor("S1") === terminalTitleAtomFor("S1")`, and after `clearTerminalTitle("S1")` a new call returns a different atom; the per-owner derived atom of `S2` does not change when the title of `S1` changes.
- [x] 3.1b Test (Red): in `src-tauri/src/terminal/session.rs` next to `title_updates_via_osc_sequence`, a test for "Icon title wins until cleared": `ESC]1;foo BEL` then `ESC]2;bar BEL` named `icon_title_wins_until_cleared`, gives `grid_snapshot().title == Some("foo")`; then `ESC]0;baz BEL` gives `Some("baz")`; then `ESC]1; BEL` (empty) after another `ESC]1;qux BEL` falls back to the window title.
- [x] 3.2 Add `programTitle`, `paneLabelParts` and `src/stores/terminalTitles.ts`.
- [x] 3.3 Feed the store from `applyUpdate` through `programTitleTarget` and clear it in `destroy` in `src/components/terminal/terminalService.ts`.
- [x] 3.4 Render the secondary title in `src/components/terminal/TerminalPane.tsx` with its own tooltip and the strict-priority classes of design D3 (name `ml-1.5 min-w-0 truncate`, row gap removed, title wrapper `min-w-0 flex-[1_1_0px] overflow-hidden` with the separator margin inside).
- [x] 3.5 Screenshot check: pane label vs the `Pane session label` requirement: muted title after the name, "A fitting name is never truncated by the title" (`feature-login-refactor` plus `vim`), a 60-character name in a pane at the minimum width (ellipsis inside the label, no overflow past the dot), "Long title truncates before the name", and a name wider than the label hides the title and ends with an ellipsis inside the label without overflowing the tab.

## 4. Capabilities spec

- [x] 4.1 After FRI-681 to FRI-685 are merged, check the evidence of `specs/terminal-capabilities/spec.md`: run `test -f` over every test path and every `code:` path cited in an `Evidence` cell, and search each `ext:` symbol in its file of the pinned wezterm checkout (the unbuilt siblings' test files must exist by then), read each row's `Status` against the merged code and the merged specs of the siblings, and edit the delta spec where they differ. No new duplicate tests are written for this spec. Rows to read with care: the search and OSC 52 rows against the built terminal-clipboard-search (06aa0ece), kitty keyboard limits and the modifyOtherKeys reset rule (re-read against `terminal-kitty-keyboard` at f0d63ff2), `OSC 99` basic form, BEL glow only, the three key hacks only while kitty keys are not active, Claude Code agent-terminal toast routing, `OSC 52` read, `?1002`, `?1003`, `?1015`, `?1016`, `OSC 1`, the inherited `TERM_PROGRAM` pass-through.
- [x] 4.2 Reconcile the `Kitty keyboard protocol not advertised` requirement of `terminal-wezterm` (renamed by `terminal-kitty-keyboard`) with the keyboard requirement of the new spec so archive does not leave two contradictory statements.

## 5. Verification

- [x] 5.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [x] 5.2 `npx tsc --noEmit`
- [x] 5.3 `pnpm test`
- [x] 5.4 `openspec validate terminal-capabilities-title-palette` passes after the 4.1 edits.
- [x] 5.5 Manual walk: switch between `v1-light`, Dracula and the default dark theme with `ls --color` and a git diff open in a session; the 16 colors change at once, including text already on screen. In a session run `printf '\e]2;Fix login\e\\'`; the label shows the session name then `Fix login` muted, and a long title truncates with a tooltip. Rename the session and confirm the title stays and the name changes. Run `printf '\e]4;1;rgb:11/22/33\e\\'` and then `printf '\e[31mx\e[0m'`: the `x` draws with the app color; switch themes and confirm that session keeps its palette (known limit).
- [x] 5.6 Scan the change directory for machine-specific absolute paths (the global git-local-path-check hook does it on commit) and audit added code comments for WHY-only.

## 6. Review fixes

- [x] 6.1 Test (Red) then fix: a fresh session reports no title until a program sets one (`session_review_tests.rs` `fresh_session_reports_no_title`, `output_without_a_title_sequence_reports_no_title`; `src/lib/paneLabelFresh.test.ts`); `session.rs` tracks `title_set` from OSC 0/1/2 and the Sun variants.
- [x] 6.2 MODIFIED `Color queries report the theme colors` in the `terminal-wezterm` delta so the archived spec holds one rule: any `OSC 4/10/11/12/17/19` set forks the session palette.
- [x] 6.3 Label layout scenarios are pure CSS: marked as screenshot/walk checks (3.5, 5.5) in the `session-panes` delta.
- [x] 6.4 Tests for `ESC[21t` silence, static blink, 10 024 retained rows and the `TERM_PROGRAM` pass-through (`session_review_tests.rs`, `pty_env_tests.rs`); evidence cells updated.
- [x] 6.5 Fix the stale doc comments of `syncDefaultColors`, `refreshTermTheme` and `applyTheme`.

## 7. Review leftovers

- [x] 7.1 Test (Red) then fix: a late attach does not revive the program title of a destroyed session (`createDestroyEpochs` in `src/components/terminal/entryLifecycle.ts`, wired in `terminalService.ts`; `destroyEpochs.test.ts`).
- [x] 7.2 The custom theme case also checks that the palette of the base theme equals v1-light (`src/lib/themeCustomPalette.test.ts`, a regression guard that was green on first run).
