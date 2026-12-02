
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
