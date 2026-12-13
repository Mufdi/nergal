# Evidence: agent-control-foundation

## Locked-test rulings

- 2026-12-13, `src-tauri/src/lib_ctl_tests.rs` `ctl_respond_takes_the_calling_webview`: the source scan matched its own file, because the test contains the literal `fn ctl_respond(`. Whether it passed depended on the directory-walk order, which differs between filesystems. Ruling: the scan skips `*_tests.rs` files. The assertion is unchanged. The file was re-locked in `.red-tests`.
- 2026-12-13, `session.tabs` reply shape: the locked Rust tests require `{"session_ids":[...]}`. The frontend handler in `src/lib/ctl/handlers.ts` was aligned to that shape. It is not a locked file.
