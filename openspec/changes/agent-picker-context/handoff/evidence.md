# Evidence: agent-picker-context (FRI-765)

## UI brief

- Surface: the agent picker (a `Dialog`, dense desktop modal). The project design system (`docs/design.md`) sets palette, type and density, so no new style was chosen.
- "Context" is a third card with the same frame and uppercase heading as "Launch options" and "Environment shells". The current row uses `bg-secondary`.
- Controls: two combobox + listbox fields with removable chips, one shared component (`ChipSearchInput`). Each placeholder names its field, so the rows need no extra label.
- Result lists open upward: the section is the last one in a centred modal.
- Focus uses `:focus`, not `:focus-visible` (ledger: Base UI dialog in WebKitGTK). No animation.
- UX laws applied: one primary action (`Enter` creates), no row for an unconfigured integration, at most 8 results.

## Commands

`wtcargo.sh picker-context test --lib -- pins_tests watch_tests pinned_notes obsidian workspaces_sessions branches db::`

```
test result: ok. 402 passed; 0 failed; 0 ignored; 0 measured; 4654 filtered out
```

`wtcargo.sh picker-context clippy --all-targets -- -D warnings`

```
Finished `dev` profile [unoptimized + debuginfo] target(s) in 50.04s
```

`rtk proxy cargo fmt --check`: no output. `tsc --noEmit`: no output.

`vitest run --maxWorkers=3 src/components/session src/components/layout/sessionContextCreate src/stores/obsidian`

```
Test Files  3 passed (3)
     Tests  25 passed (25)
```

`vitest run --maxWorkers=3 src/components src/stores src/lib/collapsedSidebar`

```
Test Files  1 failed | 204 passed (205)
     Tests  1 failed | 1606 passed (1607)
```

The failure is `src/stores/pinnedNoteToasts.test.ts`, an older test that contradicts the new requirement: it sends events for sessions that are not running and expects the text without the session name. The lead ruled that the new requirement wins and updated the test. A rerun of the same command then passed: 205 files, 1607 tests.

Every hash in `handoff/.red-tests` matches.

## Deviations from the plan

- The key, focus and list contract lives once, in `src/components/ui/ChipSearchInput.tsx`; `VaultNoteChipInput` and `LinearIssueChipInput` use it. The plan described it twice.
- No input ref prop: the picker finds the input inside the row wrapper it already holds.
- Settings note search: it now closes on blur at once (the 120 ms delay is gone), and options are out of the `Tab` order.
- The chosen issue is left out of the issue results.

## Not verified here

- There is no settings-panel test for the note search; task 10.8 (walk) covers it.
- `lib.rs` installing the refresh hook, and everything in tasks 10.3 to 10.8, need the running app.

## Review round 1

Fixes for the seven rulings (tasks 10.1 to 10.6), base `8937469d`.

### Refresh lock (ruling 5, checked by reading)

`PinnedNotesWatcherState::refresh` holds the refresh lock from the read of the pins until the watcher is replaced. The read closure locks the database and releases it before it returns, so the order is always refresh lock, then database lock, and the watcher is rebuilt without the database lock. `rebuild` is now private, so the only production route is `commands::rebuild_pinned_watcher`. Its callers, none holding the database lock at the call:

- `pin_vault_note` and `unpin_vault_note`: their database guard ends with the block that builds `paths`.
- The agent-control port `rebuild_pin_watcher`: it holds no guard.
- The stored-session hook installed in `lib.rs`: both session cores call `session_stored` after their guard is dropped (locked test `creating_a_session_refreshes_the_note_watch`).
- The startup seed in `lib.rs`: it now goes through the same function.

### Behaviour note

Ruling 4: a search with text opens its list on focus, also when the arrow keys bring the focus to it. While that list is open `↑`/`↓` move in the list, and `Escape` gives them back to the rows.

### Results

```
vitest --maxWorkers=3 src/components/session src/components/settings src/components/layout/sessionContextCreate src/stores/obsidian src/stores/pinnedNote
Test Files  8 passed (8)
     Tests  44 passed (44)

vitest --maxWorkers=2, shards 1/3, 2/3, 3/3 in parallel
Test Files  120 passed (120)   Tests  1130 passed (1130)
Test Files  119 passed (119)   Tests  1057 passed (1057)
Test Files  119 passed (119)   Tests  891 passed (891)

tsc --noEmit: no output
rtk proxy cargo fmt --check: no output
wtcargo.sh picker-context clippy -- -D warnings: Finished, no warnings
wtcargo.sh picker-context test --lib pinned_notes: 12 passed; 0 failed
```

`work-gates.sh 8937469d agent-picker-context`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | paths: src/components/session/AgentPickerContext.test.tsx (run the security reviewer and gate 4) |
| 2. Red locks | PASS | 9 locked file(s), 0 edited by a later change |

`scenario-trace.py agent-picker-context`: 34/34 scenarios named by a test.

The walk must still cover the settings label and the active descendant with the real keyboard, and composing keys under a real input method.

### Lead review of round 1

- The security row of the gates matches only file names that contain "session". The change adds no auth, secret, crypto, outbound request or raw SQL. The adversarial review did the security pass (REVIEW.md, pass 2) with no finding, and gate 4 has no new default to check.
- Accepted: when an arrow key reaches a search that still has text, its list opens, so the next arrows move inside the list until `Escape` or until the text is cleared.
- The seven findings are fixed. The lead read the whole fix diff. No separate verify run.

Whole Rust suite after round 1: 5050 + 3 passed, 0 failed, 6 ignored. Production frontend build passes. Left: the walk (11.3 to 11.8).

## Merge ruling

The locked helper `src/test/agentPickerBackend.ts` now answers `get_archived_workspaces` with an empty list, as the real command does (FRI-771 mounts that list in the sidebar). No assertion changed; the file is relocked.

## Ruling for the session opened from a pull request

The walk found that a session opened from a pull request got no offer when one of its notes changed: it was registered with the note watcher before its row was stored, so the watcher did not know it. The registration now runs after the row is stored. The locked `workspaces_sessions_pins_tests.rs` gained the same check for that kind of session; no earlier assertion changed, and the file is relocked.
