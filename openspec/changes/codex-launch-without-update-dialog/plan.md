# Plan: codex-launch-without-update-dialog

## Decisions

- **An explicit config choice wins** over the override, like the `update_plan` pair next to it. Alternative: always pass `false`. It lost because a command-line `-c` silently beats a choice the user wrote.
- **A toast, not the Codex notice banner.** The banner reports a broken state; a new version is information.

## Verified codebase facts

- `codex_launch_args` builds the whole argv: `src-tauri/src/agents/codex/update_plan_flag.rs:38`. `update_plan_args` parses the config text as a TOML table and only honours a boolean: `src-tauri/src/agents/codex/update_plan_flag.rs:8`.
- `spawn` is the only session launch and passes the config text: `src-tauri/src/agents/codex/adapter.rs:387`. Resume ids go through the same function.
- Config path and text: `src-tauri/src/agents/codex/update_plan_flag.rs:26`, `src-tauri/src/agents/codex/update_plan_flag.rs:33`.
- The raw `codex --version` output is cached by `refresh_version`, which starts a process: `src-tauri/src/agents/codex/adapter.rs:377`. Version token parsing exists in `supports_no_daemon`: `src-tauri/src/agents/codex/adapter.rs:252`.
- HTTP client pattern, 15 s timeout and generic user agent: `src-tauri/src/updater.rs:151`, `src-tauri/src/updater.rs:163`.
- Once-per-launch update toast in the frontend: `src/App.tsx:236`. Commands are registered at `src-tauri/src/lib.rs:838`.
- Existing tests that assume a single `-c` look it up by position: `src-tauri/src/agents/codex/update_plan_flag_tests.rs:102`. Three keep passing. Two break and must change: the one that asserts no `-c` at all when `update_plan` is off (`src-tauri/src/agents/codex/update_plan_flag_tests.rs:141`) and the one that strips every `-c` pair before comparing (`src-tauri/src/agents/codex/update_plan_flag_tests.rs:156`).
- Codex source, main branch, read 2026-12-21: `codex-rs/tui/src/updates.rs` returns no upgrade version when `check_for_update_on_startup` is false, for the check and for the popup. Release tags have the form `rust-v0.179.0` and `releases/latest` excludes pre-releases.
- `src-tauri/src/ctl/coverage.rs:359` lists every Tauri command with its ctl coverage; a new command needs a row there. The row is `NotAgentFacing` with a reason (`src-tauri/src/ctl/coverage.rs:5`), because no ctl command is added.
- Toasts without an id share one slot and replace each other; titles are title-cased unless `literalTitle` is set: `src/stores/toast.ts:6`, `src/stores/toast.ts:15`.
- vitest collects only `src/**/*.test.ts` and no test mounts `App`: `vitest.config.ts:13`.
- Installed Codex 0.179.0, observed 2026-12-22: `codex update` exists; `https://api.github.com/repos/openai/codex/releases/latest` answers `rust-v0.179.0`.

## Execution order

1. Launch pair in `update_plan_flag.rs`. Risk: order against `resume`; the pair is pushed before `codex_args`.
2. New `src-tauri/src/agents/codex/update_check.rs`: a pure comparison `newer_codex_release(installed, tag)`, and an async `find_codex_update(installed, config_text, fetch_tag)` that decides everything with an injected release lookup, so a test counts its calls. `installed` is `None` without a binary. The command `check_codex_update` only supplies the real inputs and the URL above. Risk: the version probe must not block the main thread; the command is async.
3. Frontend: `announceCodexUpdate(notify)` in `src/lib/codexUpdateNotice.ts` calls the command, swallows errors and emits a toast with the id `codex-update` and `literalTitle`. `App` calls it once per launch. Nergal's own toast keeps the default slot, so the two never share one.
