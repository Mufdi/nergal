# Evidence: markdown-preview-tab (FRI-786)

Base: 46439713.

## Tests

- vitest, 3 shards, on the final tree: 1214 + 1167 + 1025 = 3406 passed, 0 failed.
- Rust `full-test`: 5289 passed, 0 failed, 6 ignored in the main binary; the other binaries passed. No LOAD-SENSITIVE test.
- `clippy --all-targets -D warnings`, `cargo fmt --check` and `tsc --noEmit`: clean.
- After `full-test`, only `src/lib/openFileTab.ts` changed (no Rust).

## work-gates.sh

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical: run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 6 locked files, 0 edited by a later change |

## scenario-trace.py

28/34 scenarios named by a test. The 6 without one are in `platform-desktop-integration`, and task 8.3 says they need no new test: "Open log file on macOS", "Open log file on Linux", "Open, reveal, and downloads resolve on Windows", "Notifications display on Windows when the AUMID is registered", "Health check does not require xdg binaries on Windows", "Notification + deep-link install prerequisites are recorded".

## openspec validate

Valid, with one warning: the text of "Open file or URL via Tauri opener plugin" is longer than 500 characters.

## Deviations

- A block or heading fragment is decoded and encoded again; a leading `^` stays literal. An empty fragment is dropped.
- `docs/shortcuts.md` got one bullet for the chord, besides `docs/patterns.md` §1.3.
- A click on a toggle pill goes through the same function as the chord, so it also moves the focus to the shown view when the panel zone is focused.

## Open

Walk tasks 9.4 to 9.7.
