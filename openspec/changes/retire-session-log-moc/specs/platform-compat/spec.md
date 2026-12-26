## MODIFIED Requirements

### Requirement: libc scoped to unix targets

The `libc` crate dependency in `Cargo.toml` SHALL be declared under `[target.'cfg(unix)'.dependencies]`, not `[target.'cfg(target_os = "linux")'.dependencies]`. This makes every ungated `libc::*` call site — which are all valid POSIX calls — available on all unix-family targets including macOS without any source-level changes.

#### Scenario: All ungated libc call sites compile on macOS

- **WHEN** the crate is compiled for `aarch64-apple-darwin`
- **THEN** every existing ungated `libc::*` call site SHALL compile without errors — including but not limited to `libc::getuid` (`lib.rs:674`), `libc::statvfs` (`mcp/worktree_sessions.rs:604`), `libc::kill` (`browser.rs:411`, `pty.rs:64,109-114`), `libc::dup2` (`lib.rs:82,88`), `libc::setsid` (`pty.rs:253`), and `libc::localtime_r` (`obsidian/channels.rs:228`)

#### Scenario: Linux behavior unchanged

- **WHEN** the crate is compiled for `x86_64-unknown-linux-gnu`
- **THEN** all `libc::*` call sites SHALL compile and behave identically to before this change

#### Scenario: statvfs field-width difference handled portably

- **WHEN** `free_disk_bytes` (`mcp/worktree_sessions.rs`) multiplies `statvfs.f_bavail` by `f_frsize` and the crate is compiled for `aarch64-apple-darwin`
- **THEN** the multiplication SHALL widen both operands to `u64` (Darwin types `f_bavail` as `u32`, `f_frsize` as `u64`; Linux types both as `u64`), so it typechecks and never truncates on either target — the one libc site that required a source edit beyond the dep-scope move
