# Evidence

## Groups 1, 2, 3 and 6 (sizes, surface resolution, chords, Settings and agent control)

Commands and results:

- `pnpm test src/stores/textSize.test.ts src/hooks src/components/settings src/lib/keymap src/lib/ctl src/stores src/lib/configMerge src/components/zen src/components/linear src/components/clickup src/components/browser src/components/layout --maxWorkers=3`: Test Files 158 passed (158), Tests 1154 passed (1154).
- `tsc --noEmit`: no output.
- `GIT_CONFIG_GLOBAL=/dev/null cargo test --lib -- settings_text_size_tests ui_actions coverage settable settings_ config::`: 163 passed, 0 failed.
- `rustfmt --check` on the changed Rust files: clean.
- Locked tests of this change: all five hashes match `handoff/.red-tests`.

Not run here: the full suites, clippy and the walk.

Deviations from the plan:

- The surface resolver takes the last focused zone as an argument instead of reading `focusZoneAtom`, so `stores/textSize.ts` does not import `stores/shortcuts.ts` (which imports it, and which the terminal service of group 4 does not need).
- One function, `applyTextSize`, resolves the surface and steps the size. The dispatcher consumes the key only when a surface takes it, so a press on the sidebar or another surface passes through.
- A text size action rebound to a leader chord resolves its surface from the event target, like the other chords.
- The right panel scope attribute is on a `display: contents` wrapper around `RightPanel` in `Workspace.tsx`, not on the resizable panel.

Notes for groups 4 and 5: subscribe to `terminalFontSizeAtom` and `panelTextScaleAtom` (clamped reads).

## Groups 4 and 5 (terminal refit, right panel scale)

Commands and results:

- `pnpm test src/components/terminal src/styles src/components/editor src/components/linear src/components/git src/components/settings src/lib/ctl src/stores src/hooks src/components/plan --maxWorkers=3`: Test Files 227 passed (227), Tests 1765 passed (1765).
- `tsc --noEmit`: no output.
- Locked tests: the seven hashes match `handoff/.red-tests`.

No Rust changed in these groups.

Deviations from the plan:

- The size atoms and limits moved to `stores/textSizeAtoms.ts` (re-exported by `stores/textSize.ts`). The terminal service subscribes at load, and `stores/textSize.ts` reaches the service back through `stores/quake.ts`, so an import from it could run before its atoms exist.
- The editors request a measure through one CodeMirror extension (`components/editor/textScaleMeasure.ts`), not one effect per editor.
- `ui.action` on a text size action now answers `effect: false` when neither size changed (a surface without text, or a limit). Test: `lib/ctl/uiActionTextSize.test.ts`.

Left for the walk: the items of "Measure in the walk" in plan.md, the unit of the root variable on screen, editor re-measure after a live change, the pane minimum width, and the avatar initials.

## Adversarial review fixes (ADV1-1 to ADV1-8)

- ADV1-1: fixed. `lib/configSave.ts` keeps one save in flight per key, newest value next; `applyConfigUpdate` keeps the local value of a pending key. A later outside value applies when the last save answers.
- ADV1-2: fixed. The size chords skip while an `[aria-modal="true"]` dialog is mounted.
- ADV1-3: fixed. The filler of a one-sided diff row scales with `--panel-text-scale`.
- ADV1-4: fixed. `config.rs` reads both sizes leniently: rounded and clamped, default when not a number.
- ADV1-5: no change (ruling); atlas memory is measured in the walk.
- ADV1-6: fixed. `stores/textScaleVariable.ts` is the only writer of the variable, ahead of the editor measure.
- ADV1-7: fixed. The conflict connectors recompute one frame after a scale change.
- ADV1-8: fixed. The floating browser frame is inside the text scope.

Save echoes: the backend writes and emits `config:changed` under one write lock (`Config::update_at`), with a rising revision, so echoes follow write order. If the echo of the last save arrives after the save answered, the key is already released and the echo carries the value on screen. Only an older echo delivered that late could show an old value, and the following echoes correct it.

Commands and results:

- `pnpm test src/stores src/hooks src/components/editor src/components/git src/components/browser src/components/plan src/components/settings src/components/terminal src/styles src/lib src/components/linear src/components/layout --maxWorkers=3`: Test Files 353 passed (353), Tests 3042 passed (3042).
- `tsc --noEmit`: no output.
- `cargo test --lib config`: 138 passed, 0 failed.
- `rustfmt --check` on `config.rs`: clean.
- `cargo clippy --all-targets -- -D warnings`: finished with no warnings.
- Locked tests: the 13 hashes match `handoff/.red-tests`.

## Final gates

- Frontend suite: 365 files, 3100 tests passed. `tsc --noEmit` and the production `vite build`: no errors.
- Whole Rust suite: 5046 passed, 1 failed, on a machine at load 25 to 30. The failure, `browser_webview::review_fixes_r2_security_tests::a_page_that_rewrites_its_title_in_a_loop_does_not_flood_the_ui`, sends 1000 events against a 100 ms throttle and needs them to take under one interval. This branch does not touch that module.
- Gates script: PASS. Scenario trace: 41 of 41.
- Security reviewer: the gate asks for it because `config.rs` changed. The adversarial reviewer covered that pass: the change adds two numeric settings, clamped on read, with no new input that triggers a system action.
- Mutation: the repository has no mutation tool, so it did not run.
- Walk: see "Walk" below.
- The failed test passes alone: 1 passed in 0.43 s. The cause was the machine load.

## Walk

7.3: US layout in the isolated profile (2026-12-26); the user confirmed the chords on their own keyboard on the installed build (2026-12-27). 7.4 stays open: the computed sizes of the commit box and a small button were not measured.

## Gates (work-gates.sh)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 13 locked file(s), 0 edited by a later change |

Walk (task 7.4): Git panel at 100 and 150 seen in the GUI sandbox, nothing clipped.
