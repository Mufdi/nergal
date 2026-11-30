# Evidence: apc-size-cap (FRI-629)

## Groups 1-4 (Green)

- Builder (sonnet) implemented `ApcGuard::guard` per the state table (`Ground`, `Esc`, `InApc { kept }`, `Dropping`), returning `Cow::Borrowed` until the first changed byte. Session wiring and the throughput test switch were already in the Red commit; only `apc_guard.rs` changed (`6a80073`). The 2 locked Red files are unchanged.
- Verify: `cargo test` 1649 passed / 5 ignored; `cargo clippy --all-targets -D warnings` clean; `cargo fmt --check` clean.
- 4.4: the diff touches no TypeScript; `npx tsc --noEmit` on the same frontend tree (main checkout) is clean. This worktree has no `node_modules`.
- 4.5 throughput (`cargo test --release ... --ignored`, 64 MiB mixed output): key reader + guard 3.565 s, key reader only 3.382 s (1.054x, inside the 10 % margin), no key reader 4.113 s (run-to-run noise, single run).
- 4.6: `apc_guard.rs` has no OS-specific code (no OS `cfg`, no `std::os`, no `libc`).
- 3.1: the delta requirement was split in three (body cap, APC opening recognition, same bytes to both parsers) to clear the openspec length warning. Behavior is unchanged. `openspec validate` is valid with no warning.
- Gates: 6a, 6b, 6c, 6d PASS; Red locks PASS. One added comment, a WHY.
- Open: manual checks 4.7 and 4.8 (walk).
