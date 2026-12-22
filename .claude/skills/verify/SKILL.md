---
name: verify
description: How to verify a change in Nergal (cluihud) before committing or handing it over - the Rust and TypeScript gates, the cross-platform CI gates, and how to run the dev app or reinstall the built app for a walk. Use before any commit, when /work runs its gates or its walker, or when asked to "verifica", "corre los tests", "levanta la app", "prueba el cambio".
---

# Verify a change in Nergal

## Gates

Full check, after every significant change:

```bash
cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check && cd .. && npx tsc --noEmit
```

The single commands (check, test, clippy, fmt, tsc) are in CLAUDE.md § Verification commands. A new OS-specific seam must be `#[cfg]`-gated with a stub for the other targets: the `macos-cross-check` and `windows-check` CI jobs catch what the Linux host cannot compile.

## Run the app for a walk

- Dev: `pnpm tauri dev`.
- Installed app (what the user runs): `pnpm tauri build && sudo dpkg -i src-tauri/target/release/bundle/deb/Nergal_*.deb`. Never `cargo install --path src-tauri --force`: it shadows `/usr/bin/nergal` and skips the frontend bundle.
- Terminal-emulation changes need a real Claude Code or Codex session inside the app; check the behaviour in the rendered pane, not only in tests.
