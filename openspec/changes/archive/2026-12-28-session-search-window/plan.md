# Plan: session-search-window

## Decisions

- **The wider window is an argument of the call.** Rejected: a second setting. The user wants the agent to ask for it.
- **`get_session` takes the same argument.** Rejected: any explicit id outside the window. It would change the default behaviour of the tool.
- **The current functions stay as wrappers.** Locked tests call them.
- **The inner functions take the window as a value.** Unit tests then do not depend on any configuration.
- **A call with `days_back` reads the setting from the daemon's configuration handle.** Tests through the dispatcher then control it. The current read uses the machine's file.

## Verified codebase facts

- `list_sessions` reads the window from the configuration and keeps ended sessions by their marker (`src-tauri/src/mcp/directory.rs:118-167`). `within_window` treats 0 as live only (`:34-36`). Both read the setting with `Config::load()` (`:122`, `:200`).
- Sessions are read in creation order (`src-tauri/src/db/workspaces.rs:26`). An empty query keeps that order (`src-tauri/src/mcp/messaging.rs:711-715`). `rank_matches` computes the activity time at `:767-775`.
- The daemon context has a configuration handle with `load_read_only` (`src-tauri/src/mcp/mod.rs:795`).
- `get_session` hides an ended session outside the window (`src-tauri/src/mcp/directory.rs:179-209`). The summary trigger is at `:217-236`.
- `maybe_spawn` only records the request in tests (`src-tauri/src/mcp/summary/runner.rs:79-92`). A failed generation logs a warning and stores nothing (`:177-202`).
- `search_sessions` builds its roster from `list_sessions` (`src-tauri/src/mcp/messaging.rs:707-733`). `rank_matches` is at `:738-782`.
- The dispatch is at `src-tauri/src/mcp/mod.rs:705-724` and `:767-773`. The tool texts are at `:453-462` and `:495-503`.
- Only these two reads and `list_sessions` use the history window. `send_to_session` and `request_session_resume` take an id of any age. They do not change.
- No `nergal ctl` command mirrors `search_sessions`.

## Steps

1. `directory.rs`: add `effective_window(setting, days_back) -> u64` (0 stays 0, else the maximum). Add `list_sessions_within(ctx, exclude, window_days)` and `get_session_within(ctx, id, window_days)`. Both take the final window. The current functions call them with the setting.
2. `messaging.rs`: add `search_sessions_within(ctx, query, days_back, setting)`. It computes the window itself. Move the activity time of `rank_matches` into one function. With `days_back` and an empty query, sort by it, newest first. Then count the skipped sessions and apply the cap.
3. `mcp/mod.rs`: parse `days_back` once for both tools and refuse bad values. With `days_back`, read the setting from `ctx.ctl.config` and call the new functions. Add the argument to both schemas. `search_sessions` says `Search without days_back first`. `get_session` says `Pass the same days_back that found the session`.

## Tests

- New `src-tauri/src/mcp/search_window_tests.rs`, declared in `messaging.rs`.
- `search_sessions_tests.rs` and `directory_archive_tests.rs` are locked. Do not edit them.
- Dispatcher tests that need a window build their context with `TestEnv::with_config` (`src-tauri/src/ctl/fake_host.rs:538-564`). Its configuration file is temporary. They never assume 7 days.
- Never call `ctx.ctl.config.update` on a `CtlRuntime::headless()` context. It writes the configuration of the installed app (`src-tauri/src/ctl/mod.rs:215-221`, `src-tauri/src/config.rs:354-358`). The existing test contexts of `mcp` are headless (`src-tauri/src/mcp/search_sessions_tests.rs:20-33`, `src-tauri/src/mcp/mod.rs:1423-1433`).
- A call without `days_back` reads the setting from the machine's file. Test that half of a scenario through the inner functions, with the window as a value.
- No test asserts the whole `note` of an empty result without `days_back`. `transcript-search-fragments` extends that note.

## Builder coordination

One Builder does the group, with cargo through the batch wrapper.

- Archive `session-search-relevance` first. It modifies the `search_sessions` requirement that this change extends.
- `transcript-search-fragments` builds on this change. It comes after it.
