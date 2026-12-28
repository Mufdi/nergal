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

## Note

A request that waits for a slot keeps the config copy it loaded, as the plan says: consent turned off during that wait (up to 120 s) does not stop that one request.
