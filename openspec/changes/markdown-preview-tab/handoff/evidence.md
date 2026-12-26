# Evidence: markdown-preview-tab (FRI-786)

Base: 46439713.

## Tests

- vitest, 3 shards, on the final tree: 1230 + 1169 + 1036 = 3435 passed, 0 failed.
- Rust `full-test`: 5294 passed, 0 failed, 6 ignored in the main binary; the other binaries passed. No LOAD-SENSITIVE test.
- `clippy --all-targets -D warnings`, `cargo fmt --check` and `tsc --noEmit`: clean.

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

49/55 scenarios named by a test. The 6 without one are in `platform-desktop-integration`, and task 8.3 says they need no new test: "Open log file on macOS", "Open log file on Linux", "Open, reveal, and downloads resolve on Windows", "Notifications display on Windows when the AUMID is registered", "Health check does not require xdg binaries on Windows", "Notification + deep-link install prerequisites are recorded".

## openspec validate

Valid, with one warning (`--strict` fails on it): the text of "Open file or URL via Tauri opener plugin" is longer than 500 characters.

## Deviations

- A block or heading fragment is decoded and encoded again; a leading `^` stays literal. An empty fragment is dropped.
- `docs/shortcuts.md` got one bullet for the chord, besides `docs/patterns.md` §1.3.
- A click on a toggle pill goes through the same function as the chord, so it also moves the focus to the shown view when the panel zone is focused.

## Review fixes

- Render times, production React in node, one paragraph holding an open `[`: log lines 16 KB 0.11 s, 32 KB 0.53 s, 48 KB 1.68 s, 64 KB 4.21 s (loaded machine); 50,000 characters 0.89 s for the log and the URL shapes (less load). Without `[`: 64 KB 0.08 s. Fenced log of 250,000 characters 0.1 s. A 50,000-character run followed by 212,000 characters of ordinary markdown 4.6 s (the ordinary part alone 2.4 s).
- The window guard was checked in an offscreen WebKitGTK (API 4.0) probe of the same response decision: frames untouched, main-frame loads of a remote, `data:` and `file:` address ignored with the page left in place, reload works. The Tauri window itself was not run.

## Deviations from the fix decisions

- The window guard uses WebKit's response decision, not a Tauri `on_navigation` plugin: a navigation action carries no frame, so it would have blocked the live-preview frames. It exists on Linux only, and the refused request is still sent before the response is ignored.
- The render cost counts a run from its first `[`, not the whole run: the locked test of the size limit renders 262,144 characters in one paragraph, and without `[` the autolink pass is linear.
- A crafted text such as `[[` followed by `a#b` repeated still takes over 45 s under the budget; no action (contrived).
- The cost limit has its own notice, `This file would take too long to preview.`.
- A table or list over 50,000 characters without a blank line that holds `[` is not previewed, although it would render quickly.

## Open

Walk tasks 12.4 to 12.8.
