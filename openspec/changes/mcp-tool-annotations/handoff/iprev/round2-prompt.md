You are a senior engineer performing an independent review of a proposed implementation plan.

Evaluate it for:
1. Correctness — does the approach actually solve the stated problem?
2. Completeness — missing steps, edge cases, failure modes
3. Concurrency / state integrity — races, stale reads, lock ordering
4. Test coverage — is there a clear way to verify each change?
5. Security — auth, input validation, secret handling, injection surfaces
6. Rollback — is the change reversible? What happens on partial failure?

List issues as a numbered markdown list with severity (critical/high/medium/low). Be specific — cite sections of the plan. Do not soften findings. You may read the repository at /home/felipe/Projects/cluihud (read-only) to check the plan's code claims. The Codex source the plan cites is saved at /tmp/claude-1000/-home-felipe-Projects-cluihud/5d9d0692-4fa6-43e0-a7cd-fce25251a9ad/scratchpad/mcp_tool_call_0171.rs (openai/codex tag rust-v0.171.0, codex-rs/core/src/mcp_tool_call.rs).

Settled user decisions (do not re-litigate): send_to_session and request_session_resume run without Codex approval (accepted risk, user 2026-11-30); annotate the tool registry instead of writing default_tools_approval_mode into the user Codex config; Codex is unfrozen; no MCP protocol version bump in this change (FRI-622 owns protocol updates).

End your review with exactly one of these two lines (no quotes, no trailing content):
VERDICT: APPROVED
VERDICT: REVISE


Previous review feedback (round 1):
---
Warning: this sign-in ends between 2026-12-04 and 2026-12-07 (in 4 days at the earliest). Renewing it does not move those dates. Run claude auth login before then, or use claude setup-token for unattended jobs.
La review sigue abajo. Leí la lógica de Codex en `mcp_tool_call_0171.rs`. Los anchors principales del plan son correctos, salvo dos desvíos de líneas que anoto en el punto 9:

- `requires_mcp_tool_approval` está en `:2855`. Con `readOnlyHint: true` corta antes de mirar `openWorldHint`.
- Si falta `destructiveHint` u `openWorldHint`, el default es `true`, y eso exige approval.
- `AskForApproval::Never` rechaza con "MCP tool call requires approval, but approval policy is never" (`:1892-1899`).
- La tabla propuesta deja a las 15 tools en `NotRequired` en modo `Auto`.

Los problemas están en lo que el plan no analiza.

## Issues

1. **High — `send_to_session` está mal descrito y el plan omite su impacto de seguridad (design D2, Risks).** D2 dice que la tool "change[s] local Nergal state". No es así: `messaging.rs:322-323` llama a `delivery::drain_idle`, y `AppBridge::wake_idle` (`delivery.rs:32-40, 84+`) pega una nota en el PTY del agente destino y la submitea. Es decir, inyecta un turno de prompt en otra sesión viva, que puede estar corriendo en Bypass o con `--ask-for-approval never`. Hoy, en el preset default de Codex, el prompt de approval por llamada es el único human-in-the-loop sobre esa inyección. Con `destructiveHint: false` y `openWorldHint: false` ese gate desaparece: un Codex con prompt injection (por un archivo del repo o por contenido recibido con `read_messages`) puede mover otras sesiones sin supervisión, y el loop A→B→A queda sin humano en el medio. La decisión puede sostenerse por los controles que ya existen: kill-switch `cross_session.enabled` (default-off), participant gate, hop cap, budget, deadline, dedup, `sanitize_for_pty` y el framing "advisory" en `read_messages`. Pero el plan tiene que decirlo. Hace falta una entrada en Risks que nombre la inyección en el PTY, reconozca que se elimina el gate de Codex y liste esos controles como mitigación. D2 también debe corregir la descripción de lo que hace la tool.

2. **Medium — El cambio de comportamiento en Claude Code no está analizado (proposal Impact, design Risks).** Claude Code es el agente principal que lanza Nergal, y el plan solo dice "Claude Code and other MCP clients receive the same hints" / "Codex and Claude Code read them". Hay que verificar y documentar qué hace CC con `readOnlyHint: true`: concurrency-safe (llamadas paralelas), y si las permite sin prompt en plan mode o auto mode. Si las permite, `get_session` (que puede lanzar una llamada headless pagada, `summary/runner.rs:130-143`) pasa a correr sin gate también en CC. El paralelismo de por sí es inocuo, porque el shim es estrictamente secuencial (`shim.rs:55-115`, request→response en lockstep), pero eso también hay que dejarlo escrito. No pude verificar el comportamiento interno de CC desde el repo. Falta además un paso del walk con CC.

3. **Medium — La tarea 1.2 no es Red y la aserción es tautológica (tasks 1.2, implementation "Execution order").** `degraded_response` ya devuelve `super::tool_definitions()` tal cual (`shim.rs:160-161`), así que comparar los valores JSON completos contra `tool_definitions()` pasa antes del Green. Un test "Red" que nace verde no prueba nada del cambio. Conviene extender el test que ya existe, `degraded_tools_list_matches_registry` (`shim.rs:227`), a igualdad de valores completos, sin crear un archivo nuevo, y no presentarlo como Red. La garantía real ("el shim devuelve annotations") ya la cubre el test 1.1 sobre `tool_definitions()`.

4. **Medium — Al walk manual (2.3/2.4) le faltan precondiciones, y puede dar un falso negativo o un falso positivo.** Falta indicar:
   - (a) MCP server habilitado (default-off) y cross-session messaging habilitado (default-off). Sin esto, `send_to_session` devuelve `cross_session_disabled` aunque el approval funcione.
   - (b) `codex --version` ≥ 0.171.
   - (c) instalar con `pnpm tauri build --bundles deb` + `dpkg -i` y **reiniciar la app**, porque el daemon es quien sirve `tools/list`.
   - (d) abrir una sesión de Codex **nueva**, porque Codex lee `tools/list` al arrancar el MCP server.
   - (e) dejar la sesión destino idle para ver "delivered".

   Además, el walk cubre solo 2 de los 5 tools que cambian estado. Hay que agregar `create_worktree_session` + `cancel_worktree_request` bajo Accept edits.

5. **Low-Medium — El texto del spec fija un universal que se puede romper.** "A tool with `readOnlyHint: false` SHALL also state `destructiveHint: false`, because no Nergal tool deletes or overwrites user data" convierte una observación de hoy en un requirement. Una tool destructiva futura y legítima violaría el spec, o la empujaría a declararse falsamente no destructiva. Mejor redacción: "SHALL state `destructiveHint` explicitly; values per the table".

6. **Low — Falta un test que proteja el objetivo, no solo la tabla (design D3).** El test 1.1 fija valores, pero no expresa por qué. Conviene agregar un test que replique el predicado de Codex en modo `Auto` (readOnly → false; si no, `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) y afirme que ninguna tool requiere approval. Así, si alguien cambia `openWorldHint` de `send_to_session`, el test le avisa que rompe Accept edits, en vez de solo pedirle actualizar la tabla. Además, comparar el objeto `annotations` completo contra el JSON esperado (no campo por campo) detecta claves extra o mal escritas.

7. **Low — `get_session` con `readOnlyHint: true` no cumple la semántica del spec MCP ("does not modify its environment").** Escribe el cache de summaries en la DB (`runner.rs:147-154`) y consume cuota de un modelo externo. Risks lo menciona solo para el modo default. Si un usuario configura en Codex `approval_mode = "writes"`, para pedir approval en todo lo que no es read-only (`mcp_tool_call.rs:2877-2879`), la única tool que cuesta dinero se salta su opt-in. Se puede aceptar, pero hay que documentar ese caso.

8. **Low — El objetivo "under every Nergal preset" depende de que strict auto review esté apagado.** Con `strict_auto_review` activo, Codex ignora las annotations y siempre pide approval (`mcp_tool_call.rs:1728-1743`). Con `never`, eso termina en rechazo. Los presets de Nergal no lo activan, pero el design debe anotar esa condición.

9. **Low — Errores menores en "Verified codebase facts".**
   - El parity test del shim está en `shim.rs:227`, no en `:225`.
   - El `#[path]` del módulo de test nuevo tiene que ir al nivel de archivo de `shim.rs`. Si se declara dentro del `mod tests` inline (`shim.rs:198`), la ruta se resuelve a `src/mcp/shim/tests/...` y no compila.
   - `get_session` → `maybe_spawn`: el plan cita `directory.rs:173` en un lado y `:206` en otro. Hay que unificar.

10. **Low — Faltan rollout y rollback.** Agregar las annotations o revertirlas no tiene migración y es reversible con un revert. Pero las sesiones de Codex y CC abiertas antes del upgrade (o del rollback) siguen con el `tools/list` viejo hasta reiniciarse, y el daemon necesita que se reinicie la app. Una línea en Impact/Risks alcanza.

VERDICT: REVISE

---

Revised plan (all 10 round-1 items addressed; see design D2/D3/Risks, spec, tasks 1.1-1.4 and 2.3-2.6):
---
=== proposal.md ===
Linear: FRI-631

## Why

Codex 0.171 decides whether an MCP tool call needs approval from the tool's MCP annotations. Nergal's 15 tools declare no annotations, so Codex treats every one as destructive. With the "Accept edits" preset Codex runs with `--ask-for-approval never` and rejects every Nergal tool call. With the default preset it asks for approval on every call, even `whoami`.

## What Changes

- Each tool in the Nergal MCP registry declares the MCP `annotations` object that matches what the tool does.
- Read tools declare `readOnlyHint: true`: `whoami`, `list_sessions`, `get_session`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_pr_status`, `get_git_status`.
- Tools that change local Nergal state declare `readOnlyHint: false`, `destructiveHint: false` and `openWorldHint: false`: `send_to_session`, `read_messages` (it marks returned messages as delivered), `create_worktree_session`, `request_session_resume`, `cancel_worktree_request`.
- `openWorldHint` is `true` on two read tools that reach an outside service: `get_pr_status` reads GitHub through `gh`, and `get_session` can start a headless agent call to regenerate a stale summary. Every other tool declares `false`.
- The degraded `tools/list` of the stdio shim returns the same annotations, because it already vendors the daemon registry.
- Nergal does not write `default_tools_approval_mode` into the user's Codex config.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nergal-mcp-server`: the tool registry gains a requirement that every tool declares MCP annotations, with the classification above.

## Impact

- Code: `src-tauri/src/mcp/mod.rs` (`tool_definitions`). The shim (`src-tauri/src/mcp/shim.rs`) reuses that list and needs no change.
- Agents: Codex runs Nergal tools without approval in its default `auto` tool-approval mode, including `send_to_session`, which starts a turn in another session (risk accepted by the user, see design). Claude Code treats read-only tools as read-only and concurrency-safe; its permission rules do not change.
- Rollout: the app must restart after install, and open agent sessions keep the old tool list until they restart. A revert undoes the change.
- No config migration, no schema change, no new dependency.
- FRI-622 (parked, unmerged) also edits `tool_definitions`; its branch must rebase over this change.

=== design.md ===
## Context

Codex 0.171.0 decides MCP approval in `requires_mcp_tool_approval_for_mode` (`codex-rs/core/src/mcp_tool_call.rs:2870`, tag `rust-v0.171.0`). In its default `auto` tool-approval mode the rule is `requires_mcp_tool_approval` (`mcp_tool_call.rs:2855`): `readOnlyHint: true` never needs approval and short-circuits before the other hints; otherwise approval is needed when `destructiveHint` or `openWorldHint` is absent or `true`. With `--ask-for-approval never`, a call that needs approval fails with "MCP tool call requires approval, but approval policy is never" (`mcp_tool_call.rs:1892-1899`). Codex reads `annotations` from the server's `tools/list` entry (`mcp_tool_call.rs:2238`, `tool_info.tool.annotations`).

Nergal's tools carry no annotations, so every call needs approval, and the "Accept edits" preset (`--ask-for-approval never`, `src-tauri/src/agents/codex/adapter.rs:183`) turns that into a rejection.

Nergal advertises MCP protocol `2024-11-05` (`src-tauri/src/mcp/mod.rs:36`). Tool annotations entered the MCP spec in `2025-03-26`. Codex and Claude Code parse `annotations` as an optional field of the tool entry, independent of the negotiated version, so the hints work without a protocol bump.

Claude Code 2.1.331 maps the hints onto its tool object: `isReadOnly()` and `isConcurrencySafe()` return `annotations.readOnlyHint`, and `isDestructive()` returns `annotations.destructiveHint` (read from the installed binary, 2026-11-30). Claude Code still asks for MCP tool permission through its own permission rules; the hints do not auto-allow a tool there.

## Goals / Non-Goals

**Goals:** Codex runs every Nergal tool without approval in its default `auto` tool-approval mode, under every Nergal preset. Every MCP client gets truthful hints.

**Non-Goals:** No protocol version bump (FRI-622 owns MCP protocol updates). No change to the user's `~/.codex/config.toml`. No change to tool behavior.

## Decisions

### D1. Declare annotations in the registry, not an approval override in the Codex config

Each entry of `tool_definitions()` gets an `annotations` object. The registry is the single source for both the daemon (`mod.rs:414`) and the degraded shim (`src-tauri/src/mcp/shim.rs:161`), so one edit covers both paths.

- Alternative: register `default_tools_approval_mode = "approve"` under `[mcp_servers.nergal]` in the Codex config, as Codex does for its own message-board MCP. Rejected: it imposes a policy on the user's file, it silences approval even for a future destructive tool, and it fixes only Codex.
- Alternative: launch the "Accept edits" preset with `--ask-for-approval on-request`. Rejected: it changes what the preset means for shell commands, and the default preset would still prompt on every Nergal call.

### D2. Classification by real effect

- Read tools: `readOnlyHint: true`. `destructiveHint` is omitted, because the MCP spec defines it only for tools that are not read-only.
- `read_messages` is take-on-read: it marks the returned messages as delivered (`src-tauri/src/mcp/messaging.rs:339`). It changes state, so it declares `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`.
- `send_to_session` stores the message and, when the target session is idle, wakes it: `messaging.rs:322` calls `delivery::drain_idle`, and `SessionDelivery::wake_idle` (`src-tauri/src/mcp/delivery.rs:31-39`) pastes a sanitized note into the target agent's PTY and submits it. So it starts a turn in another live session. `request_session_resume` can deliver an optional message to a revived session the same way, behind the human approval gate. Both declare `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`: they delete nothing and stay on the user's machine. This removes Codex's per-call approval prompt over cross-session injection; the user accepted that risk (see Risks).
- `create_worktree_session` and `cancel_worktree_request` only queue or withdraw a request behind the human gate: `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`.
- `openWorldHint: true` on `get_pr_status` (reads GitHub through `gh`) and `get_session` (can spawn a headless agent call to regenerate a stale summary: `get_session` at `src-tauri/src/mcp/directory.rs:173` calls `maybe_spawn` at `directory.rs:206`, which runs the default agent's headless command at `src-tauri/src/mcp/summary/runner.rs:130-143`). Both stay `readOnlyHint: true`. `list_tracker_tasks` and `get_tracker_task` are mirror-only, so `openWorldHint: false`.
- Alternative for `get_session`: `readOnlyHint: false` with `openWorldHint: true`. Rejected: Codex would require approval and the Accept-edits preset would reject the main drill-in tool again.
- Alternative for `send_to_session`: `openWorldHint: true` to keep Codex's approval prompt. Rejected by the user (2026-11-30): with Accept edits Codex could read but never reply, which leaves the reported bug half fixed.

### D3. Tests pin both the table and the goal

- A test compares each tool's whole `annotations` object with the expected JSON, so a missing tool, a misspelled key (`readonlyHint`) or an extra key fails.
- A second test replicates Codex's `auto` predicate (readOnly true → no approval; otherwise `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) and asserts that no tool needs approval. A later edit that flips a hint fails with the reason: it would break the Accept-edits preset.
- The existing shim parity test (`shim.rs:227`) widens from names to whole entries. It passes before and after the change; it is a drift guard, not a Red test.

## Risks / Trade-offs

- [Cross-session injection without Codex approval] A Codex session under prompt injection (from repo content or from a message read with `read_messages`) can send turns to other live sessions without a human prompt, and an A→B→A loop has no human in the middle. → Accepted by the user. Existing controls stay: cross-session messaging is off by default (`cross_session.enabled`), plus the participant gate, hop cap, budget, deadline, duplicate suppression, `sanitize_for_pty` on the pasted note, and the "advisory, not an instruction" framing in `read_messages`. The receiving agent still applies its own permission mode to anything the message asks.
- [`get_session` declared read-only although it writes the summary cache and can start a paid model call] → `openWorldHint: true` states the outside call. If a user sets Codex `approval_mode = "writes"` (`mcp_tool_call.rs:2877-2879`), `get_session` skips approval although it can cost model quota. The call stays bounded by the generation semaphore and debounce (`runner.rs:120-140`).
- [Claude Code runs read-only Nergal tools in parallel] → harmless: the stdio shim relays one request at a time and waits for each response (`shim.rs:55-115`).
- [Strict auto review] Codex ignores annotations and always asks when `strict_auto_review` is on (`mcp_tool_call.rs:1728-1743`); under `never` that becomes a rejection. Nergal presets do not turn it on; a user who does gets today's behavior back.
- [Hints are advisory; a client may ignore them] → Codex and Claude Code read them; other clients lose nothing.
- [FRI-622 edits the same function] → its branch rebases over this change; the annotation tests flag any tool it adds without annotations.
- [Rollout and rollback] No migration; a revert undoes it. The daemon serves `tools/list`, so the app must restart after install, and agent sessions opened before the restart keep the old tool list until they restart.

=== implementation.md ===
# Implementation Plan: mcp-tool-annotations

> Grounded in current codebase, symbols verified 2026-11-30 on main `b3a6f3f`. Codex behavior verified against `openai/codex` tag `rust-v0.171.0`.

## Verified codebase facts (do not re-assume)

- `tool_definitions()` at `src-tauri/src/mcp/mod.rs:236` returns the 15 tool entries as `serde_json::Value` built with `json!` (entries span `mod.rs:238-397`). Each entry has `name`, `description`, `inputSchema`; none has `annotations`.
- The daemon answers `tools/list` with exactly that list: `mod.rs:414`.
- The degraded shim answers `tools/list` with the same function: `src-tauri/src/mcp/shim.rs:161`. `degraded_response` (`shim.rs:155`) and `Origin` (`shim.rs:134`) are private to `shim`, so a shim test must live in a child module of `shim`.
- Existing name-order test: `tools_list_returns_directory_and_messaging_tools` at `mod.rs:863`. Existing shim parity test compares names only: `degraded_tools_list_matches_registry` at `shim.rs:227`, inside the inline `mod tests` at `shim.rs:198`. A `#[path]` module declared inside that inline module would resolve under `src/mcp/shim/tests/` and not compile, so the drift guard extends the existing test in place.
- `src-tauri/src/mcp/worktree_sessions.rs:1120` also enumerates `tool_definitions()` names; unaffected by an added field.
- Test files attach with `#[cfg(test)] #[path = "<file>.rs"] mod <name>;` (`mod.rs:820-826`).
- `read_messages` marks returned messages delivered: `src-tauri/src/mcp/messaging.rs:339` (doc comment "take-on-read" in the tool description, `mod.rs:278`).
- `get_session` (`src-tauri/src/mcp/directory.rs:173`) may call `crate::mcp::summary::runner::maybe_spawn` (`directory.rs:206`), which runs the default agent's headless print command (`src-tauri/src/mcp/summary/runner.rs:130-143`).
- `send_to_session` wakes an idle target through `delivery::drain_idle` (`src-tauri/src/mcp/messaging.rs:322`); `SessionDelivery::wake_idle` (`src-tauri/src/mcp/delivery.rs:31-39`) pastes a sanitized note into the target PTY and submits it.
- The stdio shim relays one request at a time (`src-tauri/src/mcp/shim.rs:55-115`).
- Codex: `requires_mcp_tool_approval` (`codex-rs/core/src/mcp_tool_call.rs:2855-2868`) and `requires_mcp_tool_approval_for_mode` (`:2870-2882`). Annotations come from `tool_info.tool.annotations` (`:2238`).
- "Accept edits" maps to `--ask-for-approval never --sandbox workspace-write`: `src-tauri/src/agents/codex/adapter.rs:182-188`.

## Execution order

1. Red (test-writer): `src-tauri/src/mcp/annotations_tests.rs` (table test + Codex auto-rule test), attached at file level of `mod.rs`. The test-writer also widens the shim parity test in `shim.rs` (drift guard, green before and after).
2. Green (Builder): add an `"annotations"` object to each of the 15 entries in `tool_definitions()`, per the spec table.
3. Gates: clippy, tests, rustfmt on touched files, tsc unaffected.

## Plan

- `src-tauri/src/mcp/mod.rs`, `tool_definitions()`: add `"annotations": { ... }` after `inputSchema` in each entry. Read tools: `{"readOnlyHint": true, "openWorldHint": <bool>}`. State-changing tools: `{"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}`.
- No other production file changes.

## Per-phase risk

- [A typo in a hint key (`readonlyHint`) silently does nothing in Codex] → the Red test asserts exact camelCase keys and values per tool.
- [The shim drifts from the daemon] → the widened shim test compares whole entries, not only names.
- [A later hint flip silently breaks the Accept-edits preset] → the Codex auto-rule test fails with that reason.
- [Description text drift] → descriptions stay untouched; the diff adds only `annotations`.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test && cd .. && npx tsc --noEmit`
- `rustfmt --edition 2024 --config skip_children=true <touched files>` (never bare `cargo fmt`).
- Manual walk: tasks 2.3-2.6 (setup preconditions, Codex Accept edits, Codex default preset, Claude Code unchanged).

=== tasks.md ===
## 1. Tool annotations

- [ ] 1.1 Test (Red): in a new `src-tauri/src/mcp/annotations_tests.rs`, attached at file level of `src-tauri/src/mcp/mod.rs` with `#[cfg(test)] #[path = "annotations_tests.rs"] mod annotations_tests;`, assert for every entry of `tool_definitions()` that its whole `annotations` object equals the expected JSON from the spec table (15 tools, no extra keys, `destructiveHint` absent on read-only tools), and that every registry name appears in exactly one table row (spec scenarios "tools/list carries the annotations" and "no tool is left unclassified").
- [ ] 1.2 Test (Red): in the same file, replicate Codex 0.171's `auto` approval rule (readOnly true → no approval; otherwise `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) and assert that no tool in `tool_definitions()` needs approval; the failure message names the tool and says it would break the Codex "Accept edits" preset (spec scenario "no tool needs Codex approval in auto mode").
- [ ] 1.3 Drift guard (passes before and after Green, not Red): widen `degraded_tools_list_matches_registry` in `src-tauri/src/mcp/shim.rs` from comparing names to comparing whole tool entries with `tool_definitions()` (spec scenario "the degraded shim returns the same annotations").
- [ ] 1.4 Add the `annotations` object to each of the 15 entries of `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, per the spec table. Change nothing else in the entries.

## 2. Verification

- [ ] 2.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`, then `npx tsc --noEmit`, all green.
- [ ] 2.2 `rustfmt --edition 2024 --config skip_children=true --check` on every touched `.rs` file passes.
- [ ] 2.3 Manual walk setup: `codex --version` reports 0.171 or later; install with `pnpm tauri build --bundles deb` and `sudo dpkg -i`; restart Nergal; the MCP server and cross-session messaging are enabled in Settings.
- [ ] 2.4 Manual walk: a new Codex session launched with the "Accept edits" preset calls `whoami`, answers a message from an idle Claude Code session with `send_to_session` (status `delivered`), reads with `read_messages`, and calls `create_worktree_session` then `cancel_worktree_request`, with no `MCP tool call requires approval` error (spec scenario "Codex runs state-changing tools without an approval prompt").
- [ ] 2.5 Manual walk: a new Codex session with the default preset calls `list_sessions` and `get_session` without an approval prompt.
- [ ] 2.6 Manual walk: a new Claude Code session calls `list_sessions` and `send_to_session` and behaves as before (its own permission rules still apply).

=== specs/nergal-mcp-server/spec.md ===
## ADDED Requirements

### Requirement: Every MCP tool declares its annotations

Every tool in the Nergal MCP registry SHALL carry an MCP `annotations` object in its `tools/list` entry. The object SHALL state `readOnlyHint` and `openWorldHint` as booleans. A tool with `readOnlyHint: false` SHALL also state `destructiveHint` explicitly. A tool with `readOnlyHint: true` SHALL omit `destructiveHint`. The values SHALL follow this table:

| Tool | readOnlyHint | destructiveHint | openWorldHint |
|---|---|---|---|
| `whoami`, `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_git_status` | true | absent | false |
| `get_session`, `get_pr_status` | true | absent | true |
| `send_to_session`, `read_messages`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request` | false | false | false |

A new tool added to the registry SHALL declare its annotations in the same change that adds it.

#### Scenario: tools/list carries the annotations

- **WHEN** a client sends `tools/list` to the daemon
- **THEN** each of the 15 tools in the response has an `annotations` object equal to its row in the table above, with no other keys

#### Scenario: the degraded shim returns the same annotations

- **WHEN** the stdio shim answers `tools/list` while the daemon is unreachable
- **THEN** every tool entry, `annotations` included, equals the daemon's `tools/list` entry for the same tool

#### Scenario: no tool is left unclassified

- **WHEN** the registry is enumerated
- **THEN** every tool name appears in exactly one row of the table above, and no tool entry lacks `annotations`

#### Scenario: no tool needs Codex approval in auto mode

- **WHEN** Codex's `auto` tool-approval rule is applied to each tool's annotations (approval needed unless `readOnlyHint` is true, or both `destructiveHint` and `openWorldHint` are present and false)
- **THEN** no Nergal tool needs approval

#### Scenario: Codex runs state-changing tools without an approval prompt

- **WHEN** a new Codex 0.171 session launched by Nergal with the "Accept edits" preset (`--ask-for-approval never`), with the MCP server and cross-session messaging enabled, calls `send_to_session`, `read_messages`, `create_worktree_session` and `cancel_worktree_request`
- **THEN** every call returns its normal result, and Codex reports no `MCP tool call requires approval` error

---

Re-evaluate. Focus on whether previously-raised issues were addressed, and report only new real defects.
