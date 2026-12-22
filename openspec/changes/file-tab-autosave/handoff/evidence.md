# Evidence: file-tab-autosave

## Baseline

At `1708c08b`: cargo test 5008 passed, 0 failed, 6 ignored; clippy, fmt and tsc clean. Vitest 2898/2898 and `pnpm build` at `826d673e` (no frontend change since).

## Contract between the backend and the frontend

Fixed by the orchestrator before Red, so that both sides are written at the same time. A name here changes only with an orchestrator ruling recorded below.

Tauri commands (all `async`, blocking work off the main thread; camelCase arguments):

| Command | Arguments | Answer |
|---|---|---|
| `save_file_if_unchanged` | `sessionId`, `path`, `content`, `expected: string \| null` (`null`: the file must not exist) | `{ status: "written" }`, `{ status: "changed", disk: string }`, `{ status: "missing" }`; any failure rejects with a string |
| `write_recovery_copy` | `sessionId`, `path`, `content`, `announced: boolean` (`true`: the window shows the toast itself) | resolves with nothing; a failure rejects with a string |
| `take_recovery_notices` | none | `{ path: string }[]`: the copies never announced. The same call marks them announced and deletes copies announced more than 30 days ago |
| `open_recovery_folder` | none | resolves with nothing; it opens the folder, never a file |

- `write_file_content` and its `save_file_as_is` are no longer called by the file tab. They are removed when nothing else uses them; the behaviour their tests pin (a write through a dangling symlink) moves to the new save with `expected: null`.
- The Rust cores take their folder and the current time as arguments, so tests need no app handle and no wall clock: `commands::files::save_if_unchanged(root: &Path, path: &str, content: &str, expected: Option<&str>) -> Result<SaveOutcome, String>` with `SaveOutcome::{Written, Changed { disk }, Missing}`, and in a new module `recovery`: `write_copy(dir: &Path, original: &str, content: &str, announced: bool, now_ms: i64) -> Result<PathBuf, String>` and `take_notices(dir: &Path, now_ms: i64) -> Result<Vec<RecoveryNotice>, String>` with `RecoveryNotice { path: String }`.

Frontend entry points that tests may use (everything else is internal to the Builder):

- `FileTabEditor` with its present props; the `nergal:save-file` event is Ctrl+S.
- `closeTabAction` (user close) and `discardTabAction` (agent close, stays synchronous) in `src/stores/rightPanel.ts`.
- `flushBeforeExit()`; `hasPendingFileWork(): boolean` in the new `src/stores/fileAutosave.ts`, true while any record or copy is pending, which the window close handler in `App.tsx` checks.
- `noteFileModified(path: string): void` in `src/stores/fileAutosave.ts`, called by the `files:modified` listener.
- `announceRecoveredFiles(): Promise<void>` in the new `src/stores/fileRecovery.ts`, called once at launch.
- Both recovery toasts go through `toastsAtom` with the ids `recovery-saved` and `recovery-failed`, and never expire.

## Rulings

- A file on disk that is not valid UTF-8 at save time makes the save fail with an error (`Not saved: `), not a conflict: there is no text the notice could load.
- A dangling symlink whose target is outside the root is refused, as a live one already is. The old save followed it (found by the test-writer). A dangling link to a missing file inside the root counts as a deleted file and `Keep mine` writes through it.
- Accepted from the test-writer: `RecoveryNotice.path` is the original file path; `write_copy` creates the folder; exactly 30 days is kept; a damaged index keeps every copy on disk; `Some(text)` with the folder gone answers missing.

## Red, frontend (2026-12-22)

59 tests in 9 files, 51 fail by assertion, 8 pass (they cover behaviour that exists today). All 35 scenario titles are in test names. The three `codeEditorDirty*` files were locked by the archived terminal-links change; this change replaces the manual save they asserted, so their new hashes are in this change's `.red-tests`. The random-ordering test runs 70 seeds of 10 steps, because a mounted editor costs about 50 ms per seed.

## Red, backend (2026-12-22)

27 tests in 2 files, all fail by assertion (16 for the save, 11 for the recovery copies).

## Build, frontend

Deviations from the plan:

- The store is a plain map keyed by owner session and tab id, not a `sessionScopedMapAtom`; `onSessionPruned` reclaims it. A visible clean tab also holds a record, which is dropped when the tab is hidden.
- Exit, prune and relaunch paths reach the store through `src/lib/fileWork.ts`, so that they do not import the panel store graph.
- `flushPendingDeletes` also waits for deletes whose timer already fired, so a delete that is waiting for its copy is not lost at exit.
- `crossSession.ts` stores `{}` when the unread counts come back empty: an `undefined` map made every session prune throw in the tests that mount the app.
- The exit mark holds the copied text instead of a flag, so later typing is copied again.
- The "Saved" flash shows only for Ctrl+S, not for timed saves.

For the walk: sileo does not expand a toast that never expires, so `Show copy` and `Copy text` show on hover.

Real output, `npx tsc --noEmit` and `pnpm test` at the same time, then `pnpm build`:

```
tsc-exit 0
 Test Files  338 passed (338)
      Tests  2951 passed (2951)
test-exit 0
✓ built in 11.26s
build-exit 0
```

## Build, backend

- `save_if_unchanged` compares, writes and syncs a temporary file (`.nergal-save-<uuid>.tmp`), compares again and publishes: a rename over the resolved target, or a hard link when no file may exist (exclusive create where hard links are unsupported). `atomic_write::write_atomic` was not reused as it does not sync; `create_synced` and `sync_dir` were added next to it.
- `write_file_content` and `save_file_as_is` stay, with registration and coverage row: `files_webview_tests.rs` and `files_review_tests.rs` pin the helper, and `openspec/specs/session-fs-access` names the command. The file tab no longer needs it.
- A save by rename gives a hard-linked file a new inode and drops extended attributes; owner and group are restored where the system allows it.
- No new dependency.

Real output, `cargo fmt --check` beside `cargo clippy --all-targets -- -D warnings` then `GIT_CONFIG_GLOBAL=/dev/null cargo test`:

```
test result: ok. 5035 passed; 0 failed; 6 ignored; 0 measured; 0 filtered out; finished in 135.32s
FMT_EXIT=0 CARGO_EXIT=0
```

## Gates

The deleted test file of 6b is the rename of the FRI-705 review (`update_plan_flag_tests.rs` is now `launch_args_tests.rs`).

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 0 suppression/skip line(s); deleted tests: src-tauri/src/agents/codex/update_plan_flag_tests.rs  — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 14 locked file(s), 0 edited by a later change |

```
tsc 0
vitest: 338 files, 2951 passed
scenario-trace: 35/35
```
