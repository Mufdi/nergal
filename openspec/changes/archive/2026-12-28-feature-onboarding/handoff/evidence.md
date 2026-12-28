# Evidence: feature-onboarding (FRI-773)

## UI brief

- Surface: one Settings section, `Getting started`, first in the `About` category. No new dialog.
- Source of truth: `docs/design.md`. `Button` (default for the ask button, outline small for `Try it`), `Kbd` chips, native checkbox, hairline separators, `text-sm` titles and `text-xs` text, group labels in the small uppercase style of the palette.
- Controls: two buttons and one checkbox per row, all native, so no new primitive.
- Keyboard: the rows are reached by the dialog's existing Tab and arrow handling. Rings use `nergal-focus-ring` (`:focus`), because `:focus-visible` does not match inside a Base UI dialog in WebKitGTK.
- The greenfield design skills of the frontend-build steps were not invoked: this adds a section to an existing design system.

## Results

| Check | Result |
|---|---|
| `vitest run`, 3 shards | 3094 passed, 0 failed |
| `npx tsc --noEmit` | clean |
| `wtcargo.sh onboarding full-test` | 5048 passed, 0 failed, 6 ignored, plus 3 integration tests passed; no LOAD-SENSITIVE |
| `wtcargo.sh onboarding clippy -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `openspec validate feature-onboarding` | valid; 4 warnings about long requirement text |
| `scenario-trace.py` | 55/55 scenarios named by a test |

### work-gates.sh 9f069475

| Gate | Result | Detail |
|---|---|---|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 2 suppression lines, see below |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk or sensitive path in the diff |
| 2. Red locks | PASS | 10 locked files, 0 edited |

6b: both lines are `eslint-disable-next-line no-control-regex` (one in a locked test, one in `src/lib/onboarding/items.ts`). The regex removes control characters from the pasted line, so it has to name them.

## Added tests (unlocked)

- `src/components/settings/gettingStartedMisses.test.tsx`: misses without a scenario (Obsidian, ClickUp, Cross-session, Quake without a session, no room for a pane), Ctrl+K and the top bar Quake button, and plan step 10 for panel, Quake and pane targets.
- `src/lib/onboarding/items.test.ts`: the key allowlist.

## Deviations

- Item texts differ from the plan's catalog where the app does something else: Files is a project file browser (the changed files are in Diff); the browser has no element picker; Agent activity lists agent control calls only; worktree requests need their switch in Settings; Agent control asks for destructive calls only while free mode is off.
- `SettingsPanel`: the effect that focuses the first field on open now respects `settingsFocusOnOpenAtom`. Before, an agent's `settings.open` took the keyboard (seen on the MCP section), against the `agent-control` spec. It changes every section opened by an agent.
- No spec or doc change: no new key binding, and the specs already state the behaviour.

## For the walk

- Focus after the setup wizard closes: its focus return can land after Settings opens (plan, edge note). Not covered by tests.
- The guide skill was never installed on this machine; the tests write under temporary folders. Walk W1 to W4 must use an isolated profile, and W4 writes `nergal-guide` into the skill folders of whatever home it runs with.

## Review round

Adversarial: 3 Important and 4 nits, all fixed. New scenarios and tests: `src/components/settings/gettingStartedReview.test.tsx`. `src/test/onboardingHarness.tsx` (locked) was changed and locked again: it now sets a 20 s timeout, because each launch loads the app modules anew; no assertion changed.

| Check | Result |
|---|---|
| Vitest, 3 shards | 1123 + 1076 + 900 = 3099 passed |
| `tsc --noEmit`, `vite build` | clean |
| Rust `guide` tests (only the guide text changed after the full run of 5048) | passed |
| `scenario-trace.py` | 60/60 |
| `work-gates.sh 9f069475 feature-onboarding` | PASS, 6b WARN as above |

## Merge ruling: the Artifacts item

FRI-776 adds a right panel, and the list must cover every right panel, so it now has 21 items. The locked `gettingStarted.test.tsx` and `src/test/onboardingHarness.tsx` changed only in the new title and the count (20 to 21). Both are relocked. The guide skill names the panel too.

## Shift+Tab in Settings

The walk on the final build found that Shift+Tab stayed on a "Try it" button. WebKitGTK names that key differently (`ISO_Left_Tab`), and the focus order of Settings compared the name; it now compares the physical key, as the project convention asks. The Ship dialog had the same line and the same fix. `settingsBackTab.test.tsx` covers Settings.

## Walk

10.6: the line waited in the prompt and Enter sent it without a click (isolated profile, stub agent, 2026-12-26). The user then checked the lesson with a real agent on the installed build (2026-12-27).
