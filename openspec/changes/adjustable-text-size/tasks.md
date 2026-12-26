## 1. Sizes, limits and persistence

- [ ] 1.1 Test (Red): "Steps stop at the limits", "A stored value out of range is clamped", "A value between steps moves to the next multiple"
- [ ] 1.2 Add `terminal_font_size` and `panel_text_scale` to the config (backend fields with defaults 13 and 100, frontend type and default).
- [ ] 1.3 Add the text size store: limits, clamped reads, step and reset, one-key save, no-op before load.

## 2. Surface resolution

- [ ] 2.1 Test (Red): "Grow from a session terminal", "Shrink from the right panel", "Quake shares the terminal size"
- [ ] 2.2 Test (Red): "Reset touches only the focused surface", "Sidebar focus changes nothing", "An open dialog changes nothing"
- [ ] 2.3 Test (Red): "A full view counts as the right panel", "Palette run uses the last zone"
- [ ] 2.4 Test (Red): "A full view opened from the terminal takes the size", "An agent run acts on the full view"
- [ ] 2.5 Test (Red): "Quake above a full view keeps its chords", "A fullscreen terminal keeps the chords"
- [ ] 2.6 Add the surface resolver (order of plan.md step 2) and `data-text-scope="panel"` on the right panel, full views, detail cards and browser host.

## 3. Chords

- [ ] 3.1 Test (Red): "US layout chords", "Latin American layout chords", "Numpad chords"
- [ ] 3.2 Test (Red): "Undo still reaches the agent", "Passthrough sends Ctrl minus to the agent", "Browser toggle chord is not taken"
- [ ] 3.3 Test (Red): "Rebinding drops the default", "Another binding wins on the same key"
- [ ] 3.4 Test (Red): "Meta chords are not taken", "An existing Ctrl+0 binding survives"
- [ ] 3.5 Test (Red): "Stale override cleaned", "Colliding override cleaned" (existing tests of the modified requirement stay green)
- [ ] 3.6 Add the three registry entries, the chord matcher, the dispatcher handling and the `plus`/`minus` labels.
- [ ] 3.7 Keep an existing Ctrl+`0` override in the keymap migration.
- [ ] 3.8 Add the three rows to the coverage ledger and to the `ui.action` table.

## 4. Terminal refit

- [ ] 4.1 Test (Red): "A shown terminal resizes its PTY", "Quake refits with the session terminal", "A hidden terminal adopts the size when shown"
- [ ] 4.2 Test (Red): "A terminal starts at the saved size", "Reading mode keeps its column cap"
- [ ] 4.3 Test (Red): "A closed quake adopts the size", "A starting terminal adopts the size" (change the size between the spawn call and the attach)
- [ ] 4.4 Apply the size in the terminal service: rebuild metrics and atlas for every entry, clear the width cache, fit all, repaint displayed ones, recheck at the end of a start, refresh the pane minimum width.

## 5. Right panel scale

- [ ] 5.1 Test (Red): "Panel text scales and other text does not", "Floating detail and full view follow the scale", "Reading width follows the text"
- [ ] 5.2 Test (Red): "Commit box, placeholder and small button". Both Red tasks test the scope attribute, the CSS rules and their order, and the guard of plan.md decision 1; rendered pixels are checked in the walk.
- [ ] 5.3 Set the root variable and add the scoped CSS rules.
- [ ] 5.4 Scale the editor themes and the annotation labels, and request an editor measure on change.

## 6. Settings and agent control

- [ ] 6.1 Test (Red): "Settings changes both sizes", "A keyboard change survives a restart", "Agent control sets a size inside the range"
- [ ] 6.2 Add the two selects to Settings > Appearance.
- [ ] 6.3 Add both keys to the settable allowlist with their ranges.
- [ ] 6.4 Update `docs/shortcuts.md` (accepted shadow and reason) and `docs/patterns.md` §1.

## 7. Verification

- [ ] 7.1 `npx tsc --noEmit` and the frontend tests (`pnpm test`).
- [ ] 7.2 In `src-tauri`: `cargo clippy -- -D warnings`, `GIT_CONFIG_GLOBAL=/dev/null cargo test`, `cargo fmt --check`.
- [ ] 7.3 Walk, Latam and US layout: chords in terminal, shell pane, quake and right panel; quake over a full view; fullscreen terminal with a full view behind; Ctrl+Shift+`-` undo in the agent; `leader .` then Ctrl+`-`.
- [ ] 7.4 Walk: the items of "Measure in the walk" in plan.md, plus both sizes after a restart.
