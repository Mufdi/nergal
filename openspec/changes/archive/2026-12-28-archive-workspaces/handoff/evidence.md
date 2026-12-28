# Evidence: archive-workspaces

## Red

25 red tests (15 Rust, 10 Vitest) and 2 guards. Each red test fails on its own assertion.

## UI brief

Add feature on the existing design system; no new tokens or primitives.

- Archive button: hand-rolled `size-4` icon button on the workspace row, shown on hover beside "Remove workspace", lucide `Archive`, tooltip "Archive workspace".
- "Archived (n)" header: section-caps row with the chevron of the workspace rows; a native `button` with `data-nav-item` and `data-nav-expanded`, so arrows and Enter work.
- Rows: sidebar list row (`py-1`, `text-[11px]`, muted), one native `button` each, restore icon on hover or keyboard selection.
- Warning dialog: `confirm()` with `enterConfirms: false`, names escaped.

## Build

| Check | Result |
|---|---|
| Rust full suite (worktree cargo wrapper, `full-test`) | 5103 passed, 0 failed, 6 ignored in the library target; exit 0 |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| Vitest, 3 shards | 1117 + 1062 + 904 = 3083 passed |
| `tsc --noEmit` | clean |
| `openspec validate` | valid |
| Red locks | 10 locked files, none edited |
| `scenario-trace.py` | 24/24 scenarios named by a test |

`work-gates.sh 1241dfe3 archive-workspaces`:

| Gate | Result | Detail |
|---|---|---|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical; path `src-tauri/src/mcp/worktree_sessions.rs`; security reviewer and gate 4 pending |
| 2. Red locks | PASS | 10 locked file(s), 0 edited |

## Deviations from the plan

- `delete_rows` also reads all workspaces, so a session created during a delete is kept even if the workspace was archived meanwhile.
- `restore_workspace` is also a database method (update and read in one transaction); `set_workspace_archived` fails for an unknown id.
- The warning body comes from a builder function, as in the delete dialog: the escaping scan reads inline templates only and rejects the pre-escaped list.

## Not covered

- No test for the three "read all" readers (startup plan watcher, exit compose stop, Obsidian vault donor) or for the command registration.
- An approval or a session creation already in progress when the archive lands can still add a session to the archived workspace; it shows after a restore.
- Group 7 (walks) is open.

## Review rounds

Adversarial: 2 Important and 5 nits, all fixed. Security: 2 Important and 5 nits; both Important and 3 nits fixed, 2 nits accepted as limits that the spec now states (notes on specs, log of agent commands). Gate 4 (insecure defaults): PASS.

| Check | Result |
|---|---|
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `cargo test` (whole suite, after the last Rust edit) | 5113 + 3 passed, 0 failed, 6 ignored |
| Vitest, 3 shards | 1117 + 1062 + 906 = 3085 passed |
| `tsc --noEmit`, `vite build` | clean |
| `scenario-trace.py` | 36/36 |
| `work-gates.sh 1241dfe3 archive-workspaces` | PASS |

Verification of the fixes (round 2): 1 Important and 3 nits. The Important one (two session ids joined in one argument passed the archived check) and 2 nits are fixed with tests; 1 nit is accepted.
