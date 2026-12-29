# Evidence: markdown-translation

## Commands and results

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 442 files, 3535 tests passed |
| `pnpm build` | built |
| cargo full test (through the shared wrapper) | 5407 passed, 8 ignored in the main test binary; the other binaries passed |
| `cargo clippy --all-targets -- -D warnings` (same wrapper) | clean |
| `cargo fmt --check` | clean |

The locked test files of this change and of `shift-select-quote` keep their recorded hashes. No test was edited by the build.

## Deviations from the plan

- `#[allow(clippy::type_complexity)]` on the `translate_tests` module declaration: the locked test trips that lint.
- `src/stores/quake.ts`: the two module-level `listen` registrations now catch their rejection. A locked test imports `MarkdownView`, which loads that module without an event bridge, and vitest failed on the unhandled errors.
- The frontmatter pattern moved to `src/lib/markdown/frontmatter.ts`. Importing it from `markdownPreview` pulled the app stores into the splitter.
- `pnpm add --offline` had no registry metadata, so `package.json` and the importer entries of the lock were edited by hand and checked with `pnpm install --offline --frozen-lockfile`. No package was added to the lock.
- The Tauri command `translate_passages` registers the request id before it loads config, session and key, so an early cancel is not lost. The key is loaded there, only in API key mode.
- `cancel_translation` is also a Tauri command and has its own coverage row.
- New hook file `src/hooks/useTranslation.ts`.

## Not covered by a test

- The changed notice when a view reopens on a changed document, and the focus when the controls hide: checked once with a temporary test, then removed.
- The settings sentence and the production `TranslateEnv`.
- Manual tasks 7.3 to 7.5.

## Review fixes, round 1

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 3539 tests passed |
| cargo `test summary` | 117 passed |
| `cargo clippy --all-targets -- -D warnings` | clean |
| cargo full test | 5409 passed, 8 ignored in the main test binary; the other binaries passed |
| `cargo fmt --check` | clean |

- `authorize` in `translate.rs` holds every consent check. It runs before the wait and again with the slot, and its result is what the call gets. It does not touch the passages.
- `TranslateEnv` gained `refresh`, a no-op by default. The app env loads config, project and key there in `spawn_blocking`, and a cancel wins over that load.
- The annotation list sends a cancelable `nergal:show-annotation`; a plan that shows a translation takes it, returns to the original and then scrolls.
- Unchanged: in API key mode `run_backend` still reads the keyring on an async thread, as summaries do.

Lock update: `summaryTranslation.test.tsx` 1986b254 to 15dca92f. Commit 53a81d4d added the test "Change language opens the settings at the field"; no assertion changed.

## Ruling: more time for one locked test (2026-12-29)

`src/stores/markdownTranslation.test.tsx`, "At most 20 translated documents stay in memory": its limit goes from 5 s to 30 s. It takes about 3 s alone and timed out in full runs on a loaded machine, and the 14 tests after it then failed too. No assertion changed. Old hash `e841f85365a4c4ac0d70b92981ddf0db56b278ee`, new hash `0d63f48d93723ae2ace9dec85b55b37343d46ec8`.
