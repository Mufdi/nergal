# Evidence: toast-location

## Red

12 red tests: 9 Vitest, 3 Rust. The rest of the frontend suite stays green (3048). "An unknown corner value falls back to the default" is a guard: it passes on the stub.

## Rulings on locked tests (lead)

- `src/test/autosaveMocks.ts` is locked by the archived `base-ui-toasts` and `file-tab-autosave`. This change adds one mock line for the new notice stack; the new hash is in this change's `.red-tests`.
- `src/lib/browser/besideDock.test.ts`, locked by the archived `browser-child-webview`, goes away with its helper (plan, step 5). Its assertions on the card side moved to `NoticeStack.test.tsx`, "Worktree and resume requests stay visible beside the dock".

## UI brief

- Scope: a position change of an existing surface plus two selects. No new visual style, palette or type: `docs/design.md` 7.3 tokens apply as they are, so `ui-ux-pro-max` and `design-taste-frontend` were not invoked.
- Stack: one `pointer-events-none` fixed column at the chosen corner, `z-[60]`; the card at the window edge, toasts beside it; only classes change with the corner.
- Controls: the two fields use the existing `ui/select` primitive with a `Label htmlFor`, the same pattern as the other Settings fields. No new motion, no platform API.

## Build

- Frontend, `vitest run` in 3 shards: 1112 + 1045 + 898 = 3055 passed, 0 failed (355 files). `tsc --noEmit` clean.
- Rust, `full-test`: 5048 passed, 0 failed, 6 ignored in the main binary, the other binaries green, no load-sensitive test. `clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- Red-then-green for the dialog test: with the stack at `z-50` it failed on the level (50 vs 50); it passes at `z-[60]`.
- Docs updated: `docs/patterns.md` section 16 and the toast table of `docs/design.md`. Specs: behaviour matches the deltas, no edit.

### Deviations

- `src/lib/browser/besideDock.ts` and `besideDock.test.ts` deleted (lead ruling). Gate 6b reports the deleted test; its assertions live in `NoticeStack.test.tsx` and `toasterPosition.test.ts`.
- Task group 7 stays open (walk and verification belong to the lead).

## Gates

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 0 suppression/skip line(s); deleted tests: src/lib/browser/besideDock.test.ts  — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 4 locked file(s), 0 edited by a later change |
exit=0

## Scenario trace

```
[error] Scenario "Tab overflow and editors dropdown cover the page" (specs/live-preview-browser/spec.md) has no test that names it. Fix: name the test after the scenario (verbatim title or snake/camel identifier), or add the missing test.
scenario-trace: 22/23 scenarios named by a test
```

The one unnamed scenario, "Tab overflow and editors dropdown cover the page", was copied unchanged with its MODIFIED requirement (task 6.2): no test named it before this change.

## After the build (lead)

- The lead read the whole diff and added `src/lib/browser/menusOverPage.test.tsx`, "Tab overflow and editors dropdown cover the page": scenario-trace is now 23/23.
- `vite build`: exit 0.

## Review round 1

Adversarial reviewer: FAIL, 1 Important and 4 nits. Fixed: the which-key hint and tooltips are above the stack (`noticeStackLevel.test.tsx`), the help text, an unused mock. Accepted: action toasts can cover the Save button of Settings, which follows from the decision "toasts above dialogs".

- Frontend, 3 shards: 357 files, 3057 tests passed. `tsc --noEmit` clean.

Final gates (6b is the deleted `besideDock.test.ts`, ruled above):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 0 suppression/skip line(s); deleted tests: src/lib/browser/besideDock.test.ts  — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 6 locked file(s), 0 edited by a later change |

## The request card behind a dialog (FRI-781)

- The user chose to keep the card visible behind an open dialog. The container lost its level, so the toasts (60) and the card (59, or 49 while a dialog, the vault search or the command palette is open) sort on their own against the dialog (50).
- Tests: `requestCardLevel.test.tsx`, red before the change. The locked stack tests pass unchanged.
- `plan-gate` reports one anchor to `besideDock.ts`: this change deleted that file.
- Walk of the built app: 8.3 passes, by mouse and keyboard. The opening of the confirm dialog was seen in stills only, and the top corner on the right side only.

## Walk

7.5: isolated profile, 2026-12-26. With a docked page the toast showed in the browser corner, fully visible. The request card was not raised with a docked page.
