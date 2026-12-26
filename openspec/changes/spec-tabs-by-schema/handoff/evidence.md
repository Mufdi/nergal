# Evidence: spec-tabs-by-schema (FRI-766)

## UI brief

- The look does not change: same tab bar pills, same header, same messages.
- One addition: the `plan` tab gets the lucide `Route` icon at the size of the other tab icons (11 px) instead of the default `Cog`.
- No new controls or web capabilities, so no new primitives. The design-intelligence skills were not run; `docs/design.md` was only searched for its icon rules.

## Gates (base 256fd8a1)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 4 locked file(s), 0 edited by a later change |

`scenario-trace: 20/20 scenarios named by a test`

## Tests

- Rust, filter `openspec`: 33 passed, 0 failed (includes the 10 Red tests). The full Rust suite was not run (task 8.1).
- `cargo clippy -- -D warnings` clean; `cargo fmt --check` clean.
- Vitest, new file: 12 passed. Full suite in 3 shards: 1109 + 1055 + 895 = 3059 passed, 0 failed.
- `tsc --noEmit` clean.
- `openspec validate`: valid.

## Deviations from the plan

- `Backspace` goes back to the spec list only while the `Specs` tab shows. A restored single-spec panel holds its spec while another tab shows, and the key would have blanked that tab's text.
- `SpecContentWrapper.tsx` carries its own "No active session" placeholder; importing the private one from `RightPanel.tsx` would close an import cycle.
- Specs and docs are unchanged.

## Review round 1

Adversarial reviewer: PASS_WITH_NOTES, no Important finding, 5 nits. The lead fixed four of them and wrote their tests, because each fix is a few lines:

- ADV1-1: the panel shows "Loading..." until the first read ends, with no empty body in between.
- ADV1-2: an unsent global comment is kept per session and change.
- ADV1-3: YAML comments are cut from the schema name and from `generates`, and only the text after `artifacts:` is read.
- ADV1-4: a panel opened from one spec returns to that spec when the user goes back to Specs.
- ADV1-5 accepted: no change has a top-level `specs.md`.

`src/components/spec/SpecPanel.review.test.tsx`: 3 tests, all red without the fixes. `schema_comments_and_top_level_text_do_not_change_the_tab_order` covers ADV1-3.

- Frontend, 3 shards: 356 files, 3062 tests passed. `tsc --noEmit` clean. `vite build` exit 0.
- Rust, whole suite before these fixes: 5058 passed, 0 failed.

Final gates:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 5 locked file(s), 0 edited by a later change |

- Rust, `openspec` tests after the fixes: 24 passed.
