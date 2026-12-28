# Evidence (Green step)

## Commands and output

| Command | Result |
|---|---|
| `pnpm vitest run src/components/artifacts` | `Test Files 4 passed (4)`, `Tests 37 passed (37)` |
| `pnpm vitest run` | `Test Files 435 passed (435)`, `Tests 3476 passed (3476)` |
| `npx tsc --noEmit` | exit 0 |
| `pnpm build` | `built in 6.80s`, exit 0 |
| `wtcargo.sh edit-4 full-test` | `test result: ok. 5402 passed; 0 failed; 8 ignored`, exit 0 |
| `wtcargo.sh edit-4 clippy --all-targets -- -D warnings` | `Finished dev profile`, exit 0 |
| `cargo fmt --check` | exit 0 |

The `git hash-object` of each file in `.red-tests` matches the listed hash.

The vitest run prints a happy-dom `NotSupportedError` for iframe page loading. It comes from the existing `ArtifactsPanel.test.tsx` and fails nothing.

## Deviations

- `artifacts::collect` and `published` are removed. `scan_transcripts` plus `merge` replace them, and nothing else called them.
- The gallery control sits in a header row of the panel, shown in every state but the preview.
- If a continuation appears while the stamp of an earlier conversation is taken, the stored stamp is empty, so the next list reads it again. The plan does not name this case.
- `SessionStart` with an unchanged id remembers that id and returns nothing to scan.
- The walk tasks 7.3 and 7.4 are open.

## Gates (work-gates.sh)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | manifest changed (package.json pnpm-lock.yaml ); no auditor for it — compare with the base before blocking |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 2 suppression/skip line(s) — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 7 locked file(s), 0 edited by a later change |


The base covers the later changes of the branch: the manifest change is FRI-797 (parser already in the lockfile) and both suppressions are in the uncommitted backend of FRI-803. Walk (7.3, 7.4): seen in the GUI sandbox, with a stub agent and a fake browser.
