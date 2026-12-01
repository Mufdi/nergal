## Frontend

Scope: `git diff 1dcd0a4b..HEAD -- src/`. Static review only; no rendered checks.

### Important

None.

### Nit

1. `src/components/settings/SettingsPanel.tsx:3526` The hint's first sentence has 28 words. Split it: "Turns off Claude Code's agents view. That view opens with left arrow on an empty prompt, /background or --bg, and moves a session out of Nergal."
2. `src/components/settings/SettingsPanel.tsx:3526` The last sentence "Applies to sessions Nergal starts or resumes after the change" is stiff. Suggest: "Takes effect for sessions you start or resume from now on."
3. `src/components/settings/SettingsPanel.tsx:2160` The `agents` keywords miss "keep", "terminal" and "session". Searching "terminal" or "session" will not find the setting. "tab", "view" and "background" are covered.
4. `src/components/settings/SettingsPanel.tsx:3517` The row sits between Default Agent and the detected-agents list. It only affects Claude Code, which the label names. Acceptable; no change needed.
5. `src/stores/config.ts:22` The default `true` matches Rust (`config.rs:455`). The first paint before `get_config` resolves shows the toggle on, which is the intended state.

### Checks that passed

- Markup matches the `panel_glow` row (`SettingsPanel.tsx:2080`): same flex row, `Switch` with `id`, `aria-label`, `className="mt-0.5"`, and a `label htmlFor` matching the id.
- The id follows the `setting-<config_key>` convention.
- Saved via `handleToggleChange`, the normal `save_config` path. The key is not backend-owned: it is a plain serialized bool in `config.rs:253`.
- Type (`types.ts:52`), default (`config.ts:22`) and Rust default agree.
- Keyboard: the Radix `Switch` renders a `button`, which matches `FOCUSABLE_SELECTOR` (`SettingsPanel.tsx:2919`). The Settings nav can reach it.
- Copy is English only, with no voseo. No new colors, icons, animations or anti-slop patterns.
- SECTION_KEYWORDS: "background agents view tab" was added, so search finds the Agents section for those words.

### Needs the user's eye in the live app

- The Agents section layout: toggle spacing against the Select above and the detected-agents list below.
- The hint wraps cleanly at narrow Settings widths (it is long).
- Tab and arrow navigation lands on the switch, and Space toggles it.
- Search "agents view" and "background" in the Settings rail and confirm the Agents section appears.
- The toggle persists across a restart.

### Verdict

🟢 No Important findings. Nits are copy and search keywords only.

## Adversarial

Reviewer: adversarial · reviewed_at: 2026-12-01 · scope: `git diff 1dcd0a4b..HEAD` (25 files, +575 / -44).

### Pass 1 — Bugs

- No Important findings.
- Checked: the hoisted agent-id resolution runs after `LaunchRollback::new` (`src-tauri/src/pty.rs:1597`). An unknown adapter now drops the rollback before any shell exists. Reservation, liveness and pending prompt unwind as before.
- Checked: the DB fallback re-registers the agent before the shell starts. That matches the `register_session` contract (`src-tauri/src/agents/state.rs:279`).
- Checked: every `register_session` call for new sessions precedes `start_claude_session`. Resolving 5 s earlier changes no result.
- Checked: `adapter.spawn()` and its side effects (Codex `record_launch`, context file) stay after the shell (`src-tauri/src/pty.rs:1739`).
- Checked: `spawn_pty` has two callers only (`pty.rs:1630`, `pty.rs:2039`). The quake path passes an empty map and `agent_session = false`.
- Checked: Claude Code 2.1.333 ships `CLAUDE_CODE_DISABLE_AGENT_VIEW`. It is separate from `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, so background tasks keep working.
- [Nit] `src-tauri/src/agents/claude_code/adapter.rs:125-129` — The Claude Code `launch_env` calls `Config::load()`. That reads disk and writes `config.json.corrupt` on a corrupt config. The trait doc (`src-tauri/src/agents/mod.rs:672-673`) and the spec require a pure, side-effect-free method. Existing `spawn` tests (`adapter.rs:432` onward) now read the developer's real config too. → Reword the contract to "no writes besides `Config::load`", or pass the flag in from the caller.
- [Nit] `src-tauri/src/pty.rs:1641` vs `src-tauri/src/agents/claude_code/adapter.rs:265` — `launch_env` runs twice per launch, about 5 s apart. A toggle in that window splits the shell env from `SpawnSpec.env`. Nothing reads `SpawnSpec.env` at runtime, so the impact is nil today. → Note it in the trait doc, or compute the env once.

### Pass 2 — Security

- No Important findings.
- Checked: quake shells get no adapter env, by two guards (`pty.rs:1220`, `pty.rs:2050`). No env value reaches a log or the terminal.
- Checked: the setting is a plain bool on the normal `save_config` path. A missing key or a corrupt config both fall back to on.

### Pass 3 — Compliance

- No Important findings. Every delta requirement and scenario has an implementing path:line.
- [Nit] `src-tauri/src/agents/launch_env_agree_tests.rs:28-50` — The three agree tests return early without `codex`, `opencode` or `pi` on PATH. CI has none, so the "spawn and launch_env agree" scenario passes vacuously there. → Accept and say so in evidence.md, or mark them `#[ignore]` with the reason.
- [Nit] `openspec/specs/cc-adapter/spec.md:49` — "Fresh session spawn" still shows `env: { NERGAL_SESSION_ID: ... }` only. The Claude Code env now carries three entries by default. → Add a MODIFIED delta that says the env "includes" `NERGAL_SESSION_ID`.
- [Nit] `docs/agents/architecture.md:47` — The trait cheat sheet lists `spawn` under Lifecycle but omits `launch_env`. → Add `launch_env(session_id)` with its purity contract.
- Acceptance criteria:
  - [x] Default config keeps the session in its tab — `launch_env_tests.rs:12`, `config_keep_sessions_tests.rs:4`, `config.rs:252`.
  - [x] Turning the setting off restores Claude Code's behavior — `launch_env_tests.rs:20`, `launch_env_tests.rs:28`.
  - [x] Settings › Agents switch with the spec label — `src/components/settings/SettingsPanel.tsx:3518-3529`.
  - [x] PTY spawn uses adapter env — `pty.rs:1641`, `pty.rs:1275`; no automated test, walk 4.2/4.3 pending.
  - [x] The agent shell receives the launch env — `pty_agent_env_tests.rs:24`.
  - [x] spawn and launch_env agree — `launch_env_agree_tests.rs:28-50` (vacuous without the binaries, see Nit).
  - [x] Auxiliary shells get no agent env — `pty_agent_env_tests.rs:32`, `pty.rs:2050`.

### Harness entropy check

- Speculative abstractions: no. WHAT-comments: no; the added comments state reasons. New deps: no.

### Verdict

PASS_WITH_NOTES — The hoisted resolution keeps rollback, reservation and `spawn()` ordering intact. Aux shells stay clean. The env var exists in the installed Claude Code. Five nits cover the purity wording, vacuous CI tests and spec/doc drift. Walks 4.2 and 4.3 remain the only proof of the `start_claude_session` wiring.

## Fixes

- Nit 1 (launch_env wrote `.corrupt` through `Config::load`): fixed. New `Config::load_read_only()` in `src-tauri/src/config.rs` never writes; the Claude Code `launch_env` uses it. Test: `config_read_only_tests.rs`.
- Nit 2 (two config reads per launch): no_change_needed. `SpawnSpec.env` has no runtime reader and the shell env is authoritative; recorded in design.md Risks.
- Nit 3 ("agree" tests return early without binaries): no_change_needed. The equality is structural and the Claude Code contract is covered by the pure `cc_launch_env` tests; recorded in design.md Risks.
- Nit 4 (cc-adapter "Fresh session spawn" env text): fixed with a MODIFIED delta in `specs/cc-adapter/spec.md`.
- Nit 5 (trait cheat sheet): fixed, `launch_env` added under Lifecycle in `docs/agents/architecture.md`.
- Commit: `fix(config): Read the config without side effects in the launch env (FRI-625)`.
