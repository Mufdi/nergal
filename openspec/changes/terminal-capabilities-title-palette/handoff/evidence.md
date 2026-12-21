## Build

Green phase for FRI-680, built on the locked Red commit. Locked tests were not edited.

### Commands and results
- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing unused `pulldown-cmark` manifest warning).
- `cd src-tauri && rtk proxy cargo test`: lib `2675 passed; 0 failed; 6 ignored` plus the three integration binaries `1 passed` each. All Red Rust tests (`pty_theme_palette_tests`, `session_compat_tests` palette cases, `production_config_shares_the_process_wide_theme_cells`, `icon_title_wins_until_cleared`) pass.
- `rtk proxy cargo fmt --check`: clean after `rustfmt --edition 2024 --config skip_children=true` on `pty.rs`, `terminal/config.rs`, `terminal/session.rs`.
- `pnpm exec tsc --noEmit`: clean.
- `pnpm test`: `212 passed (212)` files, `2138 passed (2138)` tests (the 16 Red tests now pass).
- `openspec validate terminal-capabilities-title-palette`: valid (only the existing "requirement text is very long" warnings).

### Implementation notes
- Dark base values of `--terminal-ansi-0..15` were printed from `ColorPalette::default()` with a throwaway test (removed) and pasted into the default `:root` block; `v1-light`, Dracula, Monokai and Tokyo Night use the design D4 lists.
- `invalidate_all` only invalidates the differs (the signature the Red tests fix); the command wakes each terminal with the collected `notify` handles right after.
- The name span carries `ml-1.5` only when the pane has a session (a dot precedes it); a shell pane has no dot, so no separator margin is added there.

### Deviations
- None from design. Task 3.5 (screenshot) and 5.5 (manual walk) left unchecked.

### Group 4 status re-check
- `test -f` over all 47 repo paths cited in `Evidence` cells (test files and `code:` anchors): none missing, including the test files of the merged siblings (kitty keyboard, alerts, clipboard/search).
- `ext:` symbols resolved in the pinned wezterm checkout (tag 20240203-110809-5046fc22 per `Cargo.lock`): the three device-attribute requests, `xt_get_tcap`, `RequestActivePositionReport`, `StatusReport`, `get_title`, `icon_title`, `MouseEncoding` (X10, Utf8, SGR, SgrPixels, in `terminalstate/mod.rs`), `enable_title_reporting` in `term/src/config.rs`.
- Repo `code:` symbols found: `color_palette`, `enable_csi_u_key_encoding`, `scrollback_size`, `mouse_button` (pixel offsets 0), `apply_pty_env` (no `TERM_PROGRAM` assignment), `map_event`, `advance_bytes` (no OSC 7 or OSC 133 handler), `EMOJI_RE`, `atlasKey`, `CellSnapshot` (no blink field; cursor-only `blink`), `mousemove` listener (`isAltScreen && (e.buttons & 1) === 1`).
- Named tests exist: `xtversion_reports_nergal`, `synchronized_output_query_reports_recognized_but_reset`, `app_set_osc_11_keeps_precedence_over_a_new_set_colors`, `focus_change_is_reported_only_after_decset_1004`, `icon_title_wins_until_cleared`; kill switch covered in `session_kitty_keyboard_tests.rs` and `pty_kitty_keyboard_tests.rs`.
- Rows read against merged code: search, OSC 52 (1 MiB cap and silent query in `session_clipboard_tests.rs`), kitty limits (presses only, no modifier-only, no Caps Lock, Num Lock only for keypad digits under flag 8 per the kitty change spec), the three hacks (`pty_kitty_keyboard_tests.rs` expects `ESC[27;5;13~` and `\n` while inactive), BEL glow 10 s (`BELL_GLOW_MS = 10_000`), Claude Code toast routing (`pty.rs` comment on hook notification), `?1002`, `?1003`, `?1015`, `?1016`, `OSC 1`, `TERM_PROGRAM` pass-through.
- Rows changed: none. Delta spec unchanged.
- 4.2: `terminal-kitty-keyboard` already RENAMES `Kitty keyboard protocol not advertised` to `Kitty keyboard protocol is advertised and tracked` and MODIFIES it; the new spec states no "not advertised" claim and its keyboard rows match the kitty change spec, so no edit was needed in either delta. The reconciliation only materializes once the kitty change is archived before or with this one.
- 5.6: no machine path in the change directory (grep clean); no added comments in the code written for this change.

## Gates (orchestrator, base 28ba1b0d)
- work-gates.sh: 5 SKIP, 6a/6b/6c/6d PASS, Red locks PASS (6). B5 security REQUIRED by path match: covered by the batch security review.
- Full: clippy clean, cargo 2675 passed / 6 ignored, fmt clean, tsc clean, vitest 212 / 2138.
- Shared session.rs/pty.rs in this commit also carry the FRI-683 review-fix hunks (alt-screen stack clearing, terminal_input doc).

## Review fixes

- Important 1: Red `fresh_session_reports_no_title` and `output_without_a_title_sequence_reports_no_title` failed with `left: Some("wezterm")`; after `session.rs` tracks `title_set` (OSC 0/1/2 and Sun variants) both pass, and `a_title_set_by_the_program_is_reported_even_when_it_equals_the_default` keeps a program-set `wezterm` visible. TS: `src/lib/paneLabelFresh.test.ts`.
- Important 2: MODIFIED block of `Color queries report the theme colors` in the `terminal-wezterm` delta; `openspec validate` passes.
- Importants 3-4: no logic to extract (CSS only); the scenarios carry an EVIDENCE line pointing at tasks 3.5 and 5.5, which stay open for the screenshot walk.
- Importants 5-8: new tests were green on first run because the behavior already existed (regression guards, no Red possible): `window_title_report_stays_silent`, `window_title_report_alone_writes_nothing`, `blinking_text_snapshots_like_plain_text`, `scrollback_retains_ten_thousand_rows_beyond_the_screen`, `apply_pty_env_keeps_an_inherited_term_program`, `apply_pty_env_does_not_invent_a_term_program`. Evidence cells of the capabilities spec cite them.
- Nits: the three doc comments fixed. Review nits 4 (late attach) and 5 (palette in the custom theme test) were outside the three the brief named and are not changed.

## Review leftovers
- Review nit 4 (late attach): red `createDestroyEpochs is not a function` in `destroyEpochs.test.ts`; green after the epoch helper. `destroy` bumps the epoch and `applyUpdate` skips the title when the entry epoch is stale. The wiring is covered by `tsc` only.
- Review nit 5 (custom theme palette): `themeCustomPalette.test.ts` green on first run, no Red possible because the behavior already existed.

## Close checks 3 (2026-12-21, installed deb e7bf916a)
Driven with `nergal ctl` and xdotool in the test-clui session "test panes 22" (Claude Code main terminal) and its free shell pane. Program output was written to the terminal device of the pane (the same bytes a program in that terminal prints). Screenshots in the work folder walk-shots/close3/.
- 3.5 PASS. OSC 2 `vim` on the Claude Code pane: the label reads the session name, then `vim` muted (pane-label-1.png). Renamed to `feature-login-refactor` with `vim`: both whole, no truncation. A 125-character title: the name stays whole and the title ends in an ellipsis inside the label; hovering it shows the full title in a tooltip (pane-label-1.png, pane-label-tooltip.png). Pane dragged to its minimum width (about 500 px on the 2560 px window, the splitter stops there): a 60-character name plus `vim` still fit whole, with no overflow past the dot or the pane; the minimum width here is wider than a 60-character label, so the ellipsis case was checked with a 100-character name, which ends in an ellipsis inside the label, hides the title and stays inside the pane; the session tab ellipsizes too (pane-label-minwidth.png, pane-label-tab.png). Name and splitters restored.
- 5.5 PASS. Free shell pane with a 16-color swatch, `ls --color=always` and a colored `git diff`: `theme.set` v1-light, Dracula (v9-dracula) and the default dark (v1-dark) recolor all 16 colors at once, text already on screen included (theme-a.png, theme-b.png). `printf '\e]2;Fix login\e\\'` on the session: name then `Fix login` muted; the long-title tooltip is the 3.5 case; renaming the session changes the name and keeps `Fix login` (title-fixlogin-rename.png). `printf '\e]4;1;rgb:11/22/33\e\\'` then red `x`: the `x` and the color-1 cells draw #112233, and after switching to v1-light that terminal keeps its whole palette (the known limit) while the other panes recolor (osc4-theme.png). Theme restored to the user's custom theme, the shell palette reset with OSC 104 and the session name restored.
