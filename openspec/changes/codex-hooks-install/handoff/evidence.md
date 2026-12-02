
## Builder run

- `cargo clippy --all-targets -- -D warnings`: 0 errors (1 pre-existing warning: unused dependency `pulldown-cmark`).
- `cargo test`: 2090 passed, 5 ignored (includes the 4 locked Rust test files).
- rustfmt `--check` on touched files: clean.
- `tsc --noEmit`: clean. `pnpm test`: 127 files, 1365 tests passed (3 locked TS files included).
- `openspec validate codex-hooks-install`: valid (2 long-requirement warnings in spec deltas).
- Deviations: `send_hook_event` now takes `agent: Option<&str>` and returns `Outcome`; `HookAction::Send` uses `allow_hyphen_values` so `--agent codex` reaches `args`. Dialog stays open (Configure disabled) when a non-runnable target such as a Codex probe error remains, until Skip.
- The foreign-event drop is `foreign_to_session` (reads the session row's agent_id) wired right after the `accepted` check in `handle_hook_line`; the drop decision lives in `is_foreign_agent_event`. No handler-level test exists for it (only the helper truth table).
- Open: walk tasks 5.5-5.8.

## UI brief

- Surface: existing launch modal (`HooksSetupDialog`), no new layout; reuse Dialog, Button, Kbd, toast atoms and the existing text-xs/muted/destructive classes.
- Title lists targets ("Connect Nergal to Claude Code and Codex"); one block per target with its file path, `.bak` name, probe error and per-target result line.
- States: idle, busy ("Configuring..."), per-target ok/error; Configure disabled with no runnable target; Enter/Escape handlers unchanged.
- Copy is English only; `CodexHookNotice` renders `CODEX_HOOK_NOTICE_TEXT` from `src/lib/codexHookNoticeCopy.ts`.

## Review fixes

- Ruling 1: `runHooksConfigure` done = every runnable (invoked) target ok; partial-success toast keeps the `/hooks` hint; Codex-only dialog copy omits plan review/questions. New test `src/lib/hooksSetupDone.test.ts`. Setup-wizard spec reworded.
- Ruling 2: `should_drop_foreign_event` extracted in `hooks/server.rs`; tests in `hooks/server_foreign_drop_tests.rs`; task 2.1 reworded (wiring order stays walk 5.6).
- Nit: clap parse test `src/main_cli_tests.rs` (`send stop --agent codex` reaches args).
- Ruling 5 and design Risks (hooks.json key order, nested `claude -p`): done in `docs/hooks.md` and `design.md`.
- NOT done, blocked by locked tests: ruling 3 (`codexHookNoticeCopy.test.ts` pins "relaunch Nergal") and ruling 4 (`cli_send_tests.rs` `the_session_id_is_recovered_from_an_ancestor_by_the_nergal_key_only` passes agent None and expects the ancestor fallback).
- Gates: `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing unused-dependency manifest warning); `cargo test` 2095 passed, 5 ignored; rustfmt on touched files; `tsc --noEmit` no errors; `pnpm test` 1370 passed (128 files); `openspec validate codex-hooks-install` valid (length warnings only).

## Ruling on locked-test conflicts (orchestrator, 2026-12-02)

The adversarial review showed two spec defects: (1) the Codex notice only shows when hooks exist, so 'relaunch Nergal' is wrong copy; (2) the ancestor-env fallback must run only for agent-tagged (Codex) calls. Test wrong → the test-writer updates the spec scenarios and codexHookNoticeCopy.test.ts / cli_send_tests.rs and re-locks; then the Builder implements rulings 3 and 4.

### Rulings 3 and 4 (after re-lock)

- Notice copy drops "relaunch Nergal" (`src/lib/codexHookNoticeCopy.ts`); `send_hook_event_with` runs the ancestor lookup only when an agent tag is present.
- Gates: clippy --all-targets clean, cargo test 2096 passed, tsc clean, pnpm test 1370 passed, openspec validate valid.
