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
