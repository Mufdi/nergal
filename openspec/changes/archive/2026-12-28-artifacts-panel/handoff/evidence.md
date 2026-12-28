# Build evidence: artifacts-panel (FRI-776)

## UI brief

- Desktop tool side panel inside the existing design system; `docs/design.md` and `docs/patterns.md` win over the generic design skills (their fonts, motion, icon set and layout dials were not applied).
- Canon copied: `AgentActivityPanel` (DOM `data-nav-selected` cursor, window keydown gated on the panel zone, empty and loading states, `PanelHintFooter`, delay-0 tooltips on icon buttons and truncated names) and the focus return of `BrowserIframeView`.
- Primitives: native `button`, native `iframe` with an empty `sandbox`; no new component or dependency.
- UX rules in play: visible loading state, one action per control, keyboard parity with the mouse.

## Results

| Check | Result |
|---|---|
| `cargo clippy -- -D warnings` | exit 0 |
| Full Rust suite | 5074 passed, 0 failed, 6 ignored, no load-sensitive test |
| `cargo fmt --check` | clean |
| `tsc --noEmit` | 0 errors |
| vitest, 3 shards | 358 files, 3078 tests passed |
| `vite build` to a scratch folder | built |
| `openspec validate` | valid, 2 warnings on requirement length |
| Red locks | 5 of 5 unchanged |

`work-gates.sh 77d407a7 artifacts-panel`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical: run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 5 locked file(s), 0 edited by a later change |

`scenario-trace.py artifacts-panel`: 26/26 scenarios named by a test.

## Notes and deviations

- A row without a page shows `No preview`; the plan names no copy for it.
- An accepted link is returned in the parsed form of the `url` crate, and the page extension is compared without case.
- A publish without a link keeps the earlier accepted link of the same artifact.
- Subagent transcripts are searched up to 4 folders below `subagents/`.
- A Codex session sends no list request.
- Open: walk tasks 7.2 and 7.3 (the window CSP applies only in the built app).

## Adversarial round 1: fixes and ruling

Both Important findings and four of the five nits are fixed (tasks group 7). ADV1-5 is accepted: no transcript here published one artifact by both routes, so two ids for one link were never seen.

`artifacts_tests.rs` and `ArtifactsPanel.test.tsx` were relocked: tests were added for the fixes and no earlier assertion changed.

After the fixes: clippy on all targets clean; Rust 5072 passed in the library and 3 in the other binaries, 0 failed; vitest 1113 + 1069 + 897 passed; `tsc --noEmit` and the production frontend build pass.

## Security review

PASS_WITH_NOTES, 0 Important. Gate 4 (insecure defaults): PASS. The one nit, a page that is slow to draw freezes the window, is an accepted limit in plan.md.

## Final gates

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 5 locked file(s), 0 edited by a later change |

Scenario trace 28/28, plan gate PASS, validate OK.

## The slow page becomes a refusal

The probe page of SEC1-1 used 15 GB and the system stopped its process, so the first verdict (accepted) was too weak: one preview could take the memory of every other program. The preview now measures the page and refuses it before a frame exists (`previewWeight.ts`, tasks 7.4 and 7.5). The locked `ArtifactsPanel.test.tsx` gained one test, no assertion changed, and it is relocked. `src/components/artifacts`: 25 tests pass; `tsc --noEmit` clean.

## Dark tiles in a page without a background

The walk saw black areas in the preview of a plain page. A small WebKitGTK window with the same two frames reproduced it: 3 of 11 runs (2 of 3 in the first series). A background in the outer frame or in the page did not cure it (1 of 3 runs each). With its own layer for the frame: 0 of 19 runs. No automated test: the test DOM does not paint. The walk on the final build repeats it.

## Relock after the frontend review

`ArtifactsPanel.test.tsx`: two queries changed from the name "Open" to `/^Open Title/`. Ruling: every entry had a button with the same accessible name, so a screen reader could not tell them apart. The name now carries the title of the artifact; no behaviour assertion changed.
