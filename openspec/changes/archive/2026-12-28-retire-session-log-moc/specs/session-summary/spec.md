## MODIFIED Requirements

### Requirement: User-selected inference backend (off by default, two mutually-exclusive opt-in modes)

The summarizer backend SHALL be one of three user-chosen states, surfaced in settings as two **mutually-exclusive** switches (enabling one disables the other); the default is neither enabled:

- **Off (default).** Neither switch enabled → no transcript read, no model invoked, no summary. This is a fully supported steady state, not a degraded one.
- **Agent CLI (subscription, key-free).** Invoke an agent CLI in headless mode using the user's existing **subscription auth** — NO API key required. Verified key-free for all four adapters: `claude -p` / `pi -p` (clean stdout), `codex exec --output-last-message <file>` (banner on stdout, answer read from the file), `opencode run --format json` (JSONL, text parts concatenated + token totals summed). The runner SHALL resolve the binary + verified headless flags + output-extraction strategy from the **agent marked default in Settings** (`config.default_agent`, falling back to Claude Code), via a per-adapter `headless_print_command()`; an optional per-summary command overrides it. An agent without a verified headless mode produces no summary (logged). Documented tradeoff: summarization consumes the user's subscription quota/rate-limits.
- **API key (provider-agnostic).** Call a **provider-agnostic** HTTP endpoint (base URL + model + key) — NOT Anthropic-locked (OpenAI-compatible / any provider / local). The key SHALL be stored in the **OS keyring**, never in `config.json` plaintext.

The two modes SHALL NOT be active simultaneously. The runner SHALL NOT silently reuse a session's own per-session agent process (that would conflate the user's active turn). There SHALL be a single summarization entrypoint.

#### Scenario: Both switches off is a no-op

- **WHEN** neither summarizer switch is enabled
- **THEN** no transcript SHALL be read, no model invoked, the descriptor's `summary` SHALL be null, and this SHALL NOT be treated as an error

#### Scenario: Switches are mutually exclusive

- **WHEN** the user enables one summarizer mode while the other is already enabled
- **THEN** the previously-enabled mode SHALL be disabled so only one backend is ever active

#### Scenario: Agent CLI mode works on subscription with no API key

- **WHEN** the Agent CLI mode is enabled and no API key is configured
- **THEN** the runner SHALL summarize via the agent CLI headless path using the subscription, producing a non-empty summary without any key

#### Scenario: API key mode is keyring-stored

- **WHEN** the user enables the API key mode and configures a key
- **THEN** the key SHALL be persisted in the OS keyring (not `config.json`), and the runner SHALL use the configured endpoint/model

#### Scenario: Summary appears within a refresh cycle

- **WHEN** a backend is enabled and a session produces transcript activity
- **THEN** a non-empty summary SHALL appear in the session descriptor within one refresh cycle

#### Scenario: Token cost recorded when available

- **WHEN** a summary is generated and the backend reports usage
- **THEN** its token cost SHALL be recorded alongside the summary; when the backend does not report usage (e.g. headless CLI), `token_cost` MAY be null

#### Scenario: Backend unavailable handled

- **WHEN** a backend is enabled but it cannot run (agent CLI missing/unauthenticated, or key/endpoint unreachable)
- **THEN** the runner SHALL fail gracefully (no summary, logged), without blocking directory reads
