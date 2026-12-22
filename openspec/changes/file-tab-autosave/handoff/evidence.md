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

## Fix round 1

Review findings ADV1-1, ADV1-2, ADV1-4, ADV1-6, ORCH-1, SEC1-1, SEC1-2, SEC1-3. Accepted without a fix: ADV1-3, SEC1-4, SEC1-5, SEC1-6.

- Merge cleanup: `cleanupMergedSession` (`src/stores/git.ts`) saves the session's pending files (2 s limit) before `cleanup_merged_session`, for the Git panel and the PR viewer. `transitionAfterCleanupAction` waits for the recovery copy and then prunes the session state, also on `session.removed`.
- A tab close waits at most 2 s for the save, then asks. Requests for the same tab while it waits are ignored.
- A failed `Load disk version` has its own field (`loadDiskError`) and notice.
- From the start of an exit flush until `clearExitMarks`, a copy made by the prune path is unannounced and raises no toast.
- A link from the requested path to a file below `.git` or to agent configuration is refused (`is_git_internal`, `is_agent_config` in `ctl/confine.rs`). The exemption is per kind: a path requested as agent configuration does not open a link into `.git`, and the reverse.
- On Linux the new text is written to an unnamed file and named with `linkat` only to publish it; elsewhere, or where unsupported, the named temporary file stays.
- The exclusive create runs only when the hard link failed as unsupported.

`strace -f -e trace=openat,linkat,rename,renameat2,fsync,unlink` of the lib test binary (temporary folder written as `<tmp>`):

```
replacing save
openat(AT_FDCWD, "<tmp>", O_WRONLY|O_CLOEXEC|O_TMPFILE, 0664) = 3
fsync(3) = 0
openat(AT_FDCWD, "<tmp>/foo.ts", O_RDONLY|O_CLOEXEC) = 4
openat(AT_FDCWD, "<tmp>/foo.ts", O_WRONLY|O_CLOEXEC) = 4
linkat(AT_FDCWD, "/proc/self/fd/3", AT_FDCWD, "<tmp>/.nergal-save-<uuid>.tmp", AT_SYMLINK_FOLLOW) = 0
rename("<tmp>/.nergal-save-<uuid>.tmp", "<tmp>/foo.ts") = 0
unlink("<tmp>/.nergal-save-<uuid>.tmp") = -1 ENOENT

new file
openat(AT_FDCWD, "<tmp>", O_WRONLY|O_CLOEXEC|O_TMPFILE, 0666) = 3
fsync(3) = 0
linkat(AT_FDCWD, "/proc/self/fd/3", AT_FDCWD, "<tmp>/foo.ts", AT_SYMLINK_FOLLOW) = 0
```

Verification (tsc, `pnpm test`, `cargo fmt --check`, clippy then cargo test at the same time, then `pnpm build`):

```
TSC_EXIT=0 TEST_EXIT=0 FMT_EXIT=0 CARGO_EXIT=0 BUILD_EXIT=0
Test Files  339 passed (339)
     Tests  2962 passed (2962)
test result: ok. 5038 passed; 0 failed; 6 ignored
```

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 0 suppression/skip line(s); deleted tests: src-tauri/src/agents/codex/update_plan_flag_tests.rs  — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 16 locked file(s), 0 edited by a later change |

## Ruling after the verify round

The refusal of links into git and agent configuration also blocked links that existed before (`GEMINI.md` to `AGENTS.md`). New rule: the tab remembers the file its path led to when it last read it, and only a change of that file towards a protected one is refused.

- New command `file_save_target(sessionId, path)`: answers the absolute path that a save would write (string). The store calls it right before each read that fills the tab (load, refresh, `Load disk version`).
- `save_file_if_unchanged` gets one more argument, `target: string | null`. Core: `save_if_unchanged(root, path, content, expected, loaded_target: Option<&Path>)`; `None` stands for the path itself without links. The exemption per kind goes away.
- `commands::files::save_target(root: &Path, path: &str) -> Result<PathBuf, String>` is the core of the new command.
- The locked Rust tests are unlocked for the new argument and the new rule only.

## Fix round 2

- `save_target` and the command `file_save_target` (registered, coverage row). `save_file_if_unchanged` takes `target`. A protected resolved target is refused only when it differs from the loaded one (`refuse_change_to_protected`); the exemption per kind is gone.
- The store asks for the target before each read that fills a tab, and keeps it only with the text of that read. A refresh that finds the same text keeps the earlier target.

Verification (tsc, `pnpm test`, `cargo fmt --check`, clippy then cargo test at the same time, then `pnpm build`):

```
TSC_EXIT=0 TEST_EXIT=0 FMT_EXIT=0 CARGO_EXIT=0 BUILD_EXIT=0
 Test Files  340 passed (340)
      Tests  2971 passed (2971)
test result: ok. 5043 passed; 0 failed; 6 ignored; 0 measured; 0 filtered out; finished in 135.14s
✓ built in 8.86s
```

## Walk fixes

- D2 (focus lost after an outside press on a menu): `focusTerminalIfUnfocused` in `src/lib/focusTerminalZone.ts`, used by the "Open in" menu and the tab overflow menu. An element that took the focus keeps it.
- D1 (`Show copy` opened nothing): `platform_spawn::open_folder` launches the default app of `inode/directory` on Linux and falls back to the opener plugin. Used by the recovery folder, the scratchpad reveal and the folder fallback of the log. `scratchpad_reveal_in_file_manager` and `open_log_file` are async, so `xdg-mime` stays off the main thread.
- A12 (conflict notice unreadable in the light theme): the text and buttons of the conflict notice use the theme text color. The red notices too: their red text was 3.5:1 in the light theme and below 4.5:1 in other themes (computed from the values in `globals.css`).
- VER3-1: a path that leads to itself without any link is not refused.
- Checks: `tsc`, `pnpm test` (2975 passed), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (5045 passed, 6 ignored) all exit 0.
- Not verified: none of the fixes was checked in the running app.

## Walk (2026-12-22, release build, two rounds)

Round 1 (build of 39840892): 15 checks PASS, 3 defects, all fixed in 571840aa. `Show copy` opened nothing on a host with a broken `file:` handler; a click outside a menu left the keyboard nowhere (FRI-713); the yellow notice read at 1.45:1 in the light theme.

Round 2 (build of 571840aa): all PASS. Pause, tab change, session change, close and quit right after typing save the file; both conflict buttons, the deleted file, the read-only file and CRLF behave as specified; quitting in conflict leaves a copy and one toast, and `Show copy` opens the folder; notices read at 13.8:1 or better in both themes; a file opened through a link that existed before saves. A path swapped for a link to `.git/info/exclude` was refused by the root rule, because the session was a worktree; the git rule itself is covered by tests only.

## Frontend review fixes

- `Keep mine` and `Load disk version` give the editor the focus.
- The discard dialog shows the escaped file name and does not confirm with plain Enter.
- Recovery toast titles carry the file name or the count; the description keeps the paths; `Copy text` confirms with a `Copied` toast.
- The close button of a tab shows the close icon and a ring under keyboard focus.
- Editor notices wrap long paths.
- `tsc --noEmit`: exit 0. `pnpm test`: 341 files, 2987 tests passed. `openspec validate`: valid.
- Not checked in the running app: focus, toast layout and the focus ring.
