# Nergal

Linux desktop wrapper for the Claude Code CLI. Tauri 2 + React 19. The agent CLI runs in a real PTY; React panels mirror state via Jotai atoms fed by the hook pipeline and transcript watchers.

Tracker: Linear, team RR (FRI), project "Nergal". Bugs, features and ideas are issues there (classification rules in the vault note `Wiki/Linear.md`). Linear holds only live work: a daily sweep exports stale backlog and closed issues to `Projects/Nergal/Linear/FRI-n.md` in the vault and deletes them from Linear, so an id Linear cannot find lives there. Nobody writes backlog or a bug inbox in the vault by hand. Commits cite `FRI-n` as text, never a linear.app URL.

**Focus freeze (2026-10-04):** work targets Linux + Claude Code + Codex + Linear. Windows, macOS, OpenCode, Pi and ClickUp are frozen: existing code keeps compiling (the cross-platform CI gates below stay on), but no new work lands there and no new trackers are added. Codex left the freeze on 2026-11-29.

## Naming

**Nergal** end to end — brand AND internal. The legacy internal name `cluihud` was fully renamed to `nergal` (binary `nergal`, hook subcommands `nergal hook ...`, env vars `NERGAL_SESSION_ID`/`NERGAL_AGENT_ID`, IPC paths under the per-user `ipc_dir()` (`/run/user/<uid>/nergal/` on Linux, fallback `~/.local/share/nergal/ipc/`; `temp_dir()/nergal/` on macOS; named pipes on Windows) — `hook.sock` + `plan-*.fifo` + `launch-prompts/` (0600 files holding a launch prompt between Nergal's write and the shell's read), sentinel `~/.nergal-active`, config dir `~/.config/nergal/`, deep-link scheme `nergal://`, MCP server key `nergal`). A one-time startup migration (`src-tauri/src/migrate_legacy.rs`) moves any pre-existing `cluihud` local state (config dir, `~/.claude/settings.json` hook commands, sentinel, `nergal-state.json`, the conditional-hook wrapper, codex/opencode MCP registrations) to the new names so upgrading users lose nothing. `cluihud` survives only as the source-side literals inside that migration module and in archived `openspec/changes/archive/` records (historical, intentionally untouched). The local repo dir on the dev machine is still named `cluihud/` — that is just a filesystem path, not in-repo content.

## Scope — qué es y qué no es Nergal

Nergal corre **alrededor** del agente CLI, no en su lugar. Esto define el filtro de inspiración, no una lista cerrada de features.

**Estable (no negociable):**
- Siempre corre `claude` (u otro agent CLI) underneath en un PTY real. No reemplaza bash/zsh/tmux.
- No reimplementa primitives nativos del agente (slash commands, skills, agents, hooks como motor). Los **observa y augmenta** vía hook pipeline + transcript watchers.

**Abierto (evolutivo):**
- **Multi-agent / agent-agnostic**: la infraestructura existe (4 OpenSpec changes archivados 2026-05-04), pero OpenCode y Pi están congelados (ver Focus freeze arriba); Claude Code y Codex están activos. Coordinator patterns y parallel agent comparisons siguen siendo bienvenidos.
- **Surfaces alrededor del ecosistema del agente**: skills marketplace para discovery/install, MCP server propio para que el agente consulte nergal, usage dashboards, deep-link protocol — todos válidos. La línea está en "no reescribir lo que el agente ya hace", no en "ignorar el ecosistema".
- **Workflow integrations** (issue trackers, design tools, browser preview, voice input, Docker isolation) son evoluciones naturales si reducen fricción en el loop agente↔humano.

**Filtro para evaluar inspiración:**
- ¿Replica primitives del agente (tool calling propio, skill emergence, training loops)? → redirigir.
- ¿Augmenta el loop o organiza el ecosistema alrededor? → evaluar, no descartar por scope-creep.
- Tooling completamente ajeno (ej. IDEs, design tools, terminal-only utilities) puede aportar **patrones de UX** aplicables aunque la herramienta no se parezca a Nergal. La fuente es señal débil; la idea es la señal fuerte.

## Critical conventions

- **Read before Write/Edit.** Always read files before modifying.
- **App UI copy is English only** (labels, notices, toasts, buttons), even though the team talks in Spanish.
- **Comments: WHY only, never WHAT.** Document non-obvious constraints, workarounds, invariants. Restating the next line is not a comment.
- **Keyboard shortcuts use `event.code`** (not `event.key`) — WebKitGTK Linux bug. Verify `src/stores/shortcuts.ts` before adding a binding (collisions silently break flows); read [`docs/shortcuts.md`](./docs/shortcuts.md) first for the layer it belongs in and the never-bind list.
- **No `unwrap()` / `expect()` in Rust outside tests.** Propagate with `anyhow` and `?`.
- **No TODO/FIXME** — track in issues or OpenSpec changes.
- **Absolute paths in tool calls.**
- **Cross-platform invariant.** Nergal targets Linux + macOS + Windows. Every new OS-specific seam is born `#[cfg]`-gated (`cfg(unix)` for POSIX, `cfg(target_os = "linux")` for Linux-only like D-Bus/`/proc`/Secret-Service) **with a stub for the other targets** (prefer `cfg(not(unix))` for the non-POSIX branch so a hypothetical third unix target never falls through a gap), never ungated. Prefer cross-platform crates (`which`, `dirs`, `sysinfo`) over shelling out to Linux binaries (`which`, `xdg-open`, `notify-send`). Two **complementary** CI gates in `.github/workflows/ci.yml` enforce this on every `src-tauri/**` PR: `macos-cross-check` (`cargo check --target aarch64-apple-darwin` on `macos-latest`) catches macOS-breaking **Linux-only** constructs, and `windows-check` (`cargo check --target x86_64-pc-windows-msvc` on `windows-latest`) catches **ungated `std::os::unix`/`libc` seams** that compile on macOS (a unix target) but break Windows. Neither runs on the Linux dev host: the macOS objc build scripts need the macOS SDK, and `ring`'s build script needs MSVC. Both green = the cross-platform contract holds; a new ungated unix seam now fails `windows-check` at PR time rather than silently shipping.

## Verification commands

| Action | Command |
|---|---|
| Dev | `pnpm tauri dev` |
| Build | `pnpm tauri build` |
| Rust check | `cd src-tauri && cargo check` |
| Rust test | `cd src-tauri && GIT_CONFIG_GLOBAL=/dev/null cargo test` |
| Rust lint | `cd src-tauri && cargo clippy -- -D warnings` |
| Rust format | `cd src-tauri && cargo fmt --check` |
| TS check | `npx tsc --noEmit` |
| Full check | `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check && cd .. && npx tsc --noEmit` |
| Reinstall installed app | `pnpm tauri build && sudo dpkg -i src-tauri/target/release/bundle/deb/Nergal_*.deb` — covers Rust + frontend + bundled hook CLI in one shot. Do NOT use `cargo install --path src-tauri --force`: it puts a binary in `~/.cargo/bin/` that shadows `/usr/bin/nergal` for the GNOME launcher (user PATH is inherited) and skips the Tauri frontend bundling step, producing ghost windows. |

Run the full check after significant changes. `GIT_CONFIG_GLOBAL=/dev/null` keeps the machine's global git hooks out of the test repositories: with hooks installed, the suite takes more than twice as long.

## Release commands

Cutting a release ("cortemos v0.1.X", `pnpm release`, release.yml) and the signing setup live in the `release` skill (`.claude/skills/release/SKILL.md`): load it before any release work.

macOS bundles are unsigned at the OS level (no `codesign`/`notarytool`: Gatekeeper warning, right-click → Open) and Windows bundles have no Authenticode signature (SmartScreen prompt, More info → Run anyway; auto-update still works through it). The deferred signing procedures are in the skill.

### Key rotation

Regenerate the keypair, swap both repo secrets, replace `plugins.updater.pubkey` in `tauri.conf.json`, then cut a new release. AppImages signed with the old key cannot verify updates signed with the new key — this is expected behaviour and the only mitigation is for affected users to download the next release manually from GitHub.

## Documentation TOC

Read on demand when working in the relevant area:

- [`docs/architecture.md`](./docs/architecture.md) — stack, file tree, IPC patterns, event flow.
- [`docs/conventions.md`](./docs/conventions.md) — Rust + React/TS coding standards.
- [`docs/hooks.md`](./docs/hooks.md) — hook system, plan-review flow, ask-user interception, settings.json snippet.
- [`docs/design.md`](./docs/design.md) — design system (visual): R0162 YAML tokens + components + decision rules. Read before touching UI.
- [`docs/patterns.md`](./docs/patterns.md) — interaction patterns: keyboard nav tiers, chip-strips, file picker, focus zones. Read before adding shortcuts or panel navigation.
- [`docs/shortcuts.md`](./docs/shortcuts.md) — layer conventions, never-bind list, deliberate shadows. Read before adding or changing any keybinding.
- [`openspec/specs/`](./openspec/specs/) — feature contracts. Read the relevant spec before implementing or proposing a change.
