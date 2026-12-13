# Evidence: agent-control-foundation

## Locked-test rulings

- 2026-12-13, `src-tauri/src/lib_ctl_tests.rs` `ctl_respond_takes_the_calling_webview`: the source scan matched its own file, because the test contains the literal `fn ctl_respond(`. Whether it passed depended on the directory-walk order, which differs between filesystems. Ruling: the scan skips `*_tests.rs` files. The assertion is unchanged. The file was re-locked in `.red-tests`.
- 2026-12-13, `session.tabs` reply shape: the locked Rust tests require `{"session_ids":[...]}`. The frontend handler in `src/lib/ctl/handlers.ts` was aligned to that shape. It is not a locked file.
- 2026-12-13, FRI-688 adds commands and MCP tools, so five FRI-687 locks pinned counts that had to grow. `src-tauri/src/ctl/bridge_tests.rs` builds `ConfirmPrompt` as a struct literal and gained the new `details` field. `src-tauri/src/mcp/ctl_dispatch_tests.rs` `the_tool_list_is_unchanged` asserts 17 tools (`ctl` and `ctl_help` added). `src-tauri/src/ctl/registry_tests.rs` `PUBLIC_NAMES` lists the 56 public commands. `src-tauri/src/ctl/execute_tests.rs` compares the help list with the public registry count, which `PUBLIC_NAMES` pins. `src/lib/ctl/handlers.test.ts` lists the 36 frontend commands and mocks `listen` and `generateId`, because `handlers.ts` now imports `shortcuts.ts`. All five files were re-locked.
