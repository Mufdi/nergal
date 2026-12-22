# Implementation Plan: terminal-capabilities-title-palette

> Grounded in the worktree at commit 5c302e31, symbols verified 2026-12-09. Built last in the batch: re-read `session.rs`, `types.rs` and `terminalService.ts` after the earlier changes merge, since their line numbers move.

## Verified codebase facts (do not re-assume)

- `NergalTerminalConfig` holds `color_palette: ColorPalette` (set to `ColorPalette::default()` at `src-tauri/src/terminal/config.rs:50`) and a `ColorCell`. `color_palette()` clones it and overrides only `foreground` and `background` from the cell (`config.rs:92-98`). `ColorCell` is `Arc<RwLock<Option<([u8;3],[u8;3])>>>` (`config.rs:7-8`) with a process-wide static (`:10-17`). `set_colors(cell, fg, bg)` is at `:19-23`.
- `with_colors(colors)` builds a config around a private cell; tests use it (`src-tauri/src/terminal/session_compat_tests.rs:55-60`, `set_colors` calls at `:64`, `:74`, `:84`, `:98`, `:110`). Keep `set_colors` and `with_colors` signatures; add the ANSI slot beside them.
- `TerminalSession.palette` is set once from `config.color_palette()` (`session.rs:228`, field `:144-148`) and used only by `color_to_rgba` in the snapshot (`:917-918`). `color_to_rgba` reads `palette.colors.0[idx]` (`:1123-1134`).
- wezterm `TerminalState::palette()` returns the forked application palette when `OSC 4` ran, else `config.color_palette()`: wezterm checkout `term/src/terminalstate/mod.rs:660-664`. `palette_mut()` forks on first `OSC 4` (`:670`). Terminal derefs to `TerminalState`, so `self.terminal.palette()` is callable from `session.rs`.
- `OSC 4` queries answer from `self.palette()` of the terminal state, so overriding indices 0-15 in `NergalTerminalConfig::color_palette()` makes queries and drawing agree.
- The Tauri command is `set_terminal_default_colors(fg, bg)` at `src-tauri/src/pty.rs:3316`, registered at `src-tauri/src/lib.rs:531`. It does not touch live grids. `terminal_attach` shows how to invalidate a differ and wake a terminal (`pty.rs:3321-3352`); `resize` does the same through `instance.terminal.differ` and `instance.terminal.wake()` (`pty.rs:1538-1541`). `PtyManager.instances` maps pty id to instance (`pty.rs:3330`).
- Frontend sync: `syncDefaultColors()` at `terminalService.ts:146-157` parses `TERM_THEME.foreground` and `.background` with `cssColorToRgb` (`src/components/terminal/cssColor.ts:4`) and invokes the command. It runs at module load (`:198-199`) and from `restyleTerminals` (`:221-222`), which a `MutationObserver` on `data-theme` triggers (`:281-296`). `restyleTerminals` ends with `paintAll(entry)` per entry.
- `refreshTermTheme()` reads `--terminal-surface`, `--terminal-foreground`, `--theme-font-terminal` (`src/components/terminal/theme.ts:20-33`). `TERM_THEME` has background, foreground, cursor, cursorAccent, selectionBackground (`theme.ts:7-13`).
- Tokens live in `src/styles/globals.css`: dark default `--terminal-surface` at `:90`, light at `:169` (`:root[data-theme="v1-light"]` starts `:126`), Dracula block starts `:408`, Monokai `:442`, Tokyo Night `:476`. `v1-light` is the only light theme; `v6-nothing` through `v12-mono-vampire`, `v2-editorial` and `v3-crystal` are dark.
- Custom themes keep the base id in `data-theme`: `applyTheme` sets `snapshot.base` (`src/lib/themes.ts:490-513`) and `applySnapshot` writes `root.dataset.theme = snapshot.base` (`:516`). They inherit the base theme's CSS tokens with no change.
- The title: `GridUpdate.title: Option<String>` (`types.rs:67`), differ compares it (`differ.rs:67`), the entry stores it (`terminalService.ts:107`, `:1635`). Session entries are keyed by session id (`entries.get(entry.sessionId)`, `:1056`). Shell panes use `freeShellKey` keys (`src/lib/paneLayout.ts:71`).
- The label: `paneLabelText(pane, sessionName)` returns `"Shell"` for a shell pane and the name otherwise (`src/lib/paneLabelText.ts:3-6`); `paneLabel` computes visibility and tone (`src/lib/paneLabel.ts`); `TerminalPane.tsx:137-185` renders the tab with a `Tooltip` that cancels when the text does not overflow (`:172-178`). Tests: `src/lib/paneLabelText.test.ts`, `src/lib/paneLabel.test.ts`.
- `openspec/specs/session-panes/spec.md` requirement `Pane session label` starts at line 415 and ends before `Plain shell pane` (`:468`); `The shell pane label` at `:643` says a shell pane reads `Shell`.
- Existing capability-relevant tests to cite in the matrix: kitty keyboard silence `session.rs:1474` and the `Kitty keyboard protocol not advertised` requirement (`openspec/specs/terminal-wezterm/spec.md:176`), which FRI-683 modifies; modifyOtherKeys `session.rs:1489-1496`; `2026` query `session.rs:1526`; color query tests `session_compat_tests.rs`.
- `TERM` and `COLORTERM` are set at `pty.rs:1286-1287`; no `TERM_PROGRAM` assignment or removal exists in `src-tauri/src`, so a value inherited from the launching terminal reaches the PTY (`pty_env_tests.rs` uses `clean_builder()` and does not exercise inheritance).
- wezterm `enable_title_reporting` is off by default, so `CSI 21t` stays silent (checkout `terminalstate/mod.rs:2050-2060`).

## Execution order

1. Rust: config ANSI slot and palette (`config.rs`), session palette source (`session.rs`), command (`pty.rs`, `lib.rs` unchanged name).
2. CSS tokens (`globals.css`).
3. TS: `theme.ts` reads tokens, `terminalService.ts` sync, pure `parseAnsiTokens`.
4. Title: `terminalTitles.ts`, `paneLabelText.ts` helper, `terminalService.ts` feed, `TerminalPane.tsx`.
5. Spec `terminal-capabilities` re-check against merged code (last).
6. Manual walk.

## Per-section plan

### 1. Backend palette
- `config.rs`: add `AnsiCell = Arc<RwLock<Option<[[u8;3];16]>>>`, a static `SHARED_ANSI`, `shared_ansi()`, `set_ansi(cell, palette) -> bool` (returns true when the stored value changed). Add `with_theme(colors, ansi)`; `NergalTerminalConfig::new()` becomes `with_theme(shared_colors(), shared_ansi())` (production sessions come from `new()`: `pty.rs:186`, `session.rs:225`, `:241`), and `with_colors(colors)` delegates with a private empty ANSI cell. Add `#[cfg(test)] fn ansi_cell(&self) -> &AnsiCell` and `colors_cell` so a test can assert `Arc::ptr_eq(NergalTerminalConfig::new().ansi_cell(), &shared_ansi())` without writing the static. In `color_palette()`, after the fg/bg override, write indices 0-15 from the ANSI slot when set (`SrgbaTuple::from((r,g,b))` as for fg/bg).
- `session.rs`: drop the `palette` field and its construction; in `grid_snapshot` bind `let palette = self.terminal.palette();` once before the row loop and pass `&palette` to `color_to_rgba`. Check the borrow: `self.image_registry` is mutated inside the loop, `palette` is an owned clone, so no conflict.
- `pty.rs`: plain `#[tauri::command] set_terminal_default_colors(app: tauri::AppHandle, fg, bg, ansi: Option<[[u8;3];16]>)` (sync on purpose: the pushes at startup, `terminalService.ts:233-234` then `main.tsx:18`, must apply in arrival order; `app` and not `State<'_, _>` because the blocking closure is `'static`). Inline: `set_colors`, then `store_theme_palette(cell, ansi) -> bool` (`None` clears the slot). Only when it returned true: `tauri::async_runtime::spawn_blocking` a closure that calls `app.try_state::<PtyManager>()` (pattern at `pty.rs:1442`, `:3046`), locks `instances`, collects each `terminal.differ` and wake handle, releases the lock, then `invalidate_all(handles)`. An fg/bg change alone never invalidates.
- Tests: every Rust test of this change builds sessions with `NergalTerminalConfig::with_theme(private_colors, private_ansi)` (private cells, as `session_compat_tests.rs:55-60` does for colors) and never writes `SHARED_ANSI`, because tests that assume the default red (`session.rs:1347`) run in parallel.
- Cross-platform: nothing OS-specific.

### 2. Tokens
- `globals.css`: 16 `--terminal-ansi-N` lines in the dark default block (values equal to `ColorPalette::default().colors.0[0..16]`: print them once from a throwaway test, paste into CSS, delete the test), 16 in `v1-light` (list in design D4), 16 each in Dracula, Monokai, Tokyo Night with the published palettes. No Tailwind `--color-*` mapping needed.

### 3. Frontend sync
- `theme.ts`: add `TERM_THEME.ansi: string[]` (16 entries, default empty) and read the tokens in `refreshTermTheme`, overwriting all 16 entries on every refresh (an empty string when a token is missing; do not copy the keep-previous pattern of `if (fg) TERM_THEME.foreground = fg`, `theme.ts:30-32`). A pure `readAnsiTokens(get: (name: string) => string): string[]` does that and is tested. Add a pure `readAnsiPalette(values: string[]): [number,number,number][] | null` in a new `ansiPalette.ts` using `cssColorToRgb`, returning `null` unless all 16 parse.
- `terminalService.ts`: `syncDefaultColors` always passes `ansi: readAnsiPalette(TERM_THEME.ansi)` (`null` when a token does not parse, which clears the backend slot). The early return when fg/bg do not parse (`terminalService.ts:182`) stays: nothing is pushed then, ANSI included.
- `src/lib/themes.ts`: extract `resolveThemeSnapshot(themeId, customs)` (pure) from `applyTheme` (`themes.ts:490-513`) for the custom-theme test.

### 4. Title
- `src/stores/terminalTitles.ts`: `terminalTitlesAtom`, `terminalTitleAtomFor(sessionId)` (`selectAtom`, memoized in a module `Map` and deleted from it by `clearTerminalTitle`), `setTerminalTitle(sessionId, title|null)` (no-op when equal), `clearTerminalTitle`, and the pure `programTitleTarget(entryKey)` (key without `::`, else `null`).
- `src/lib/paneLabelText.ts`: add `programTitle(raw, sessionName)` and `paneLabelParts(pane, sessionName, rawTitle)` per design D2 (C0, DEL, C1 and bidi controls removed, `Array.from` cap of 200 code points); a shell pane gets no title.
- `terminalService.ts:1635` (`applyUpdate`): `const target = programTitleTarget(entry.sessionId)`; write the store only when `target !== null`; clear in `destroy` (`:813`). `dropShellEntry` needs no clear.
- `TerminalPane.tsx`: read `terminalTitleAtomFor(pane.sessionId)`, render the secondary span with its own `Tooltip` and overflow check; name span `ml-1.5 min-w-0 truncate` (row `gap-1.5` removed; the margin separates it from the dot); title wrapper `min-w-0 flex-[1_1_0px] overflow-hidden` with an inner `ml-1.5 block truncate` span; no percentage cap.

### 5. Capabilities spec re-check
- The spec cites its evidence per row. After the sibling changes merge, check every cited path with `test -f`, read every row against the merged code and the merged specs, and edit the delta spec where reality differs. Rows that depend on an unbuilt sibling are written from its plan as it stands (terminal-kitty-keyboard after review round 1 at commit 9e9ba211, terminal-alerts-progress final at 83e608b2, terminal-clipboard-search Red at 79a491fe): its partial limits and its routing rules.
- Verified code facts behind the `partial` rows: `?1002` drags are forwarded only when `entry.isAltScreen && (e.buttons & 1) === 1` (`terminalService.ts` mousemove handler); `?1016` reports `x_pixel_offset: 0` and `y_pixel_offset: 0` (`session.rs:854`, `:887`); wezterm `get_title()` returns the `OSC 1` icon title first (`terminalstate/mod.rs:642-644`, `performer.rs:724-745`); the screen keeps `physical_rows + scrollback_size` lines (`screen.rs:70`).

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | `State<PtyManager>` locking order deadlocks with a session lock | Never hold `instances` while locking a differ; collect handles first |
| 1 | Existing `set_colors` tests break | Signatures unchanged; run `session_compat_tests.rs` |
| 1 | Parallel tests race on the shared ANSI static | Private cells everywhere in tests; helper takes the cell as a parameter |
| 1 | Palette push freezes the UI behind a full PTY | Production sessions read a private ANSI cell (`new()` not wired to the shared cell) | `new()` declared as `with_theme(shared_colors(), shared_ansi())` and a `ptr_eq` test (task 1.1b) |
| 1 | Sync command stores inline; `spawn_blocking` collects handles under the lock and invalidates |
| 1 | Startup pushes apply out of order | Sync command keeps arrival order (an async command would not) |
| 2 | Dark base differs from today's colors | Extract values from `ColorPalette::default()` in code, not by eye |
| 3 | Startup order: palette pushed before sessions exist | Slot is process-wide and read at construction and per snapshot |
| 4 | Label overflows narrow panes, or the title cuts a fitting name | Strict priority by zero flex-basis (name `min-w-0 truncate`, title wrapper `flex-[1_1_0px]`, separators as margins), no percentage cap; screenshot at the minimum pane width and with a long name plus a short title |
| 4 | Spinner title re-renders every pane | Per-owner derived atom |
| 5 | Spec over-promises | Re-check task is a gate before archive |

## Builder coordination

This change is built last. Rebase on the merged batch first. Shared files and the hunks this change touches:

| File | This change touches | Earlier changes touched |
|---|---|---|
| `src-tauri/src/terminal/session.rs` | `palette` field removal, `color_to_rgba` call sites in `grid_snapshot` | FRI-684 cell and cursor build (`:911-924`, `:981`); FRI-681 hyperlink and wrapped fields; FRI-682 alert handling; FRI-683 key input |
| `src-tauri/src/terminal/types.rs` | none | FRI-681, FRI-682, FRI-684 |
| `src/components/terminal/terminalService.ts` | `syncDefaultColors`, title feed at `applyUpdate`, `destroy` cleanup | FRI-684 paint and blink; FRI-681 hover and click; FRI-683 key handler; FRI-685 selection and search |
| `src-tauri/src/terminal/config.rs`, `src-tauri/src/pty.rs` | palette slot, command signature | FRI-683 may touch `enable_kitty_keyboard` in `config.rs` and key paths in `pty.rs` |
| `openspec/specs/terminal-wezterm/spec.md` (delta) | ADDED palette requirement | FRI-681 to FRI-685 modify other requirements; no overlap expected |
