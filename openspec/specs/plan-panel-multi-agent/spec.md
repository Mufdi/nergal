# plan-panel-multi-agent Specification

## Purpose
TBD - created by archiving change plan-panel-multi-agent. Update Purpose after archive.

## Requirements

### Requirement: PlanCapability enum models agent-specific plan persistence

The `AgentAdapter` trait SHALL expose `fn plan_capability(&self, session: &Session, cwd: &Path) -> PlanCapability`. The `PlanCapability` enum SHALL have exactly two variants in v1:

- `FileBased { dir: PathBuf, label: String }` — the agent persists plans as markdown files in a discoverable directory. `dir` is the absolute resolved path to scan; `label` is the agent's display name used in the panel UI.
- `NotApplicable` — the agent has no file-based plan model; the Plans panel SHALL be hidden for this session.

The default trait impl SHALL return `NotApplicable`. Adding new variants is a non-breaking change for adapters that don't claim them.

#### Scenario: CC adapter declares FileBased
- **WHEN** `cc_adapter.plan_capability(session, cwd)` is called
- **THEN** the result is `FileBased { dir: <resolved>, label: "Claude Code" }`
- **AND** `<resolved>` is computed per the CC plans-directory resolution rules in the `cc-adapter` spec

#### Scenario: OpenCode adapter declares NotApplicable
- **WHEN** `opencode_adapter.plan_capability(session, cwd)` is called
- **THEN** the result is `NotApplicable`
- **AND** the rationale (opencode plan mode is read-only and refuses to write `.opencode/plans/*.md` per upstream issue #11078) is captured in the source comment

#### Scenario: Codex adapter declares NotApplicable
- **WHEN** `codex_adapter.plan_capability(session, cwd)` is called
- **THEN** the result is `NotApplicable`

#### Scenario: Pi adapter declares NotApplicable
- **WHEN** `pi_adapter.plan_capability(session, cwd)` is called
- **THEN** the result is `NotApplicable`

### Requirement: list_session_plans command delegates to active adapter

The `list_session_plans` Tauri command SHALL resolve the active session's `agent_id`, look up the adapter via `AgentRegistry`, call `plan_capability(session, cwd)`, and return a structured response. The response wire shape SHALL be:

```
{ capability: "FileBased", dir: string, plans: PlanSummary[] }
| { capability: "NotApplicable", plans: [] }
```

`plans` MUST be sorted by modified time descending. The command MUST NOT hardcode any path — the current `cwd.join(".claude").join("plans")` literal is removed.

#### Scenario: CC session with plans
- **WHEN** `list_session_plans` is called for a CC session whose resolved plans dir contains `plan-a.md` and `plan-b.md`
- **THEN** the response shape is `{ capability: "FileBased", dir: "<resolved>", plans: [..., ...] }`
- **AND** the plans are sorted by modified time descending

#### Scenario: OpenCode session
- **WHEN** `list_session_plans` is called for an OpenCode session
- **THEN** the response is `{ capability: "NotApplicable", plans: [] }`

#### Scenario: Codex session
- **WHEN** `list_session_plans` is called for a Codex session
- **THEN** the response is `{ capability: "NotApplicable", plans: [] }`

#### Scenario: Pi session
- **WHEN** `list_session_plans` is called for a Pi session
- **THEN** the response is `{ capability: "NotApplicable", plans: [] }`

### Requirement: get_session_plan_capability command exposes capability without scanning

The Tauri command `get_session_plan_capability(session_id) -> PlanCapabilityWire` SHALL return the active capability for a session without performing a filesystem scan. This is used by the frontend to decide panel visibility before incurring scan cost.

#### Scenario: Capability query is cheap
- **WHEN** the frontend calls `get_session_plan_capability` for any session
- **THEN** the response is computed from in-memory adapter state + settings.json reads only
- **AND** no directory scan is performed

### Requirement: Plans entry hidden from right-panel chrome when NotApplicable

The frontend SHALL omit the "Plans" entry from the right-panel switcher chrome when the active session's `plan_capability` is `NotApplicable`. The omission SHALL be reactive: switching from a `FileBased` session to a `NotApplicable` session SHALL remove the entry without requiring a panel re-mount.

#### Scenario: Switching to Codex hides Plans
- **WHEN** the active session changes from a CC session (FileBased) to a Codex session (NotApplicable)
- **THEN** the Plans entry SHALL be removed from the right-panel switcher chrome
- **AND** if Plans was the currently visible panel, it SHALL transition to the configured fallback panel (default: Activities)

#### Scenario: Switching back to FileBased restores Plans
- **WHEN** the active session changes from a NotApplicable session to a FileBased session
- **THEN** the Plans entry SHALL reappear in the switcher

#### Scenario: No active session
- **WHEN** no session is active
- **THEN** the Plans entry SHALL behave as before (panel visible but empty) — no NotApplicable semantics applied

### Requirement: FileBased empty state surfaces resolved path and contextual hint

When the Plans panel renders for a `FileBased` session and the scanned directory is empty, the empty state SHALL display the resolved directory path AND a secondary hint specific to the agent.

#### Scenario: CC session with empty plans dir
- **WHEN** a CC session's resolved plans dir exists but contains no `.md` files
- **THEN** the panel renders primary text `"No plans found at <path>"`
- **AND** secondary text `"Check plansDirectory in ~/.claude/settings.json"`

#### Scenario: Resolved dir does not exist on disk
- **WHEN** the resolved dir for a FileBased session does not exist on disk
- **THEN** the same empty state renders (no error)
- **AND** the secondary hint guides the user to the configuration that controls the path

### Requirement: Decorative plans_directory nergal config field removed

The `Config::plans_directory` field in `~/.config/nergal/config.json` SHALL be removed from the active config schema. The corresponding form field in `SettingsPanel.tsx` SHALL be removed. Plan path resolution SHALL come from the agent adapter's `plan_capability()`, not from nergal's own config.

#### Scenario: Legacy config tolerated on load
- **WHEN** nergal loads a `config.json` containing a legacy `plans_directory` field from a previous version
- **THEN** the field SHALL be ignored without error
- **AND** the config SHALL load successfully
- **AND** on next save, the field SHALL NOT be re-emitted

#### Scenario: Settings UI no longer shows the field
- **WHEN** the user opens Settings → relevant section
- **THEN** no `plans_directory` form input is rendered
- **AND** the new behavior (path comes from agent) is documented inline or in a tooltip

### Requirement: Plan approval fails if an edited plan cannot be saved

When submitting a plan decision after the user has edited the plan, the save of the edited content SHALL be persisted before the decision is sent. If the save fails, the submission SHALL return an error and the decision SHALL NOT be sent, so the user is never left believing an unsaved edit was applied while the CLI proceeds on the stale plan.

#### Scenario: save failure blocks approval

- **GIVEN** the user edited the plan and then approves it
- **WHEN** persisting the edited plan content fails (e.g. read-only directory)
- **THEN** the submission returns an error, the approval is not sent to the CLI, and the UI surfaces the failure

#### Scenario: successful save proceeds to approval

- **GIVEN** the user edited the plan and then approves it
- **WHEN** the edited content saves successfully
- **THEN** the approval is sent and the CLI re-reads the edited plan from disk

### Requirement: Single decision emission on every plan-review path

The plan-review hook SHALL emit exactly one `hookSpecificOutput` decision to stdout for every resolution path — a real user decision, the wall-clock backstop, or the dead-GUI fallback. No path SHALL write two concatenated decision objects.

#### Scenario: wall-clock backstop emits one deny

- **GIVEN** a plan review where the user never responds
- **WHEN** the wall-clock backstop fires
- **THEN** the hook writes a single well-formed deny decision (with the timeout message) to stdout and the agent does not hang

#### Scenario: dead-GUI fallback emits one deny

- **GIVEN** a plan review in progress
- **WHEN** the Nergal GUI process dies before the user responds
- **THEN** the hook writes a single well-formed deny decision (with the GUI-gone message) to stdout

#### Scenario: normal decision emits one output

- **WHEN** the user approves or rejects the plan in the GUI
- **THEN** the hook writes exactly one corresponding allow/deny decision to stdout

### Requirement: Agent control decides a plan review through the same FIFO

`plan.approve` and `plan.reject` SHALL call the same core as the Tauri command `submit_plan_decision`: the save of a dirty plan, then the atomic claim of the registered FIFO, the decision payload (`{"approved":true}`, or `{"approved":false,"message":<deny text>}` with the `YOUR PLAN WAS NOT APPROVED.` preamble) and the bounded write. The caller SHALL NOT supply the FIFO path: the core SHALL read the registration of the session, and a ctl decision SHALL claim exactly the registration its dialog showed. A review that was released or answered SHALL return `no_pending_review`. The read of the registration SHALL NOT consume it. The plan manager entry written by the plan-review hook SHALL be keyed by the Nergal session id (the key of the FIFO registration and of the `plan:ready` payload), and the plan under review SHALL be stored in a slot that only the hook writes, so the plan list's `load_plan` and the ctl `plan.load` do not replace it.

#### Scenario: The FIFO path comes from the registration

- **GIVEN** session `S1` registered FIFO `F` and session `S2` registered FIFO `G`
- **WHEN** `plan.reject session_id=S1 feedback="x"` runs
- **THEN** `F` SHALL receive the decision and `G` SHALL receive nothing

#### Scenario: Peek does not consume

- **GIVEN** a registered FIFO for `S1`
- **WHEN** `plan.get session_id=S1` reports `pending_review: true`
- **THEN** a later `plan.approve` SHALL still find the registration

#### Scenario: One builder for the deny text

- **WHEN** the panel path and the ctl path both build the deny payload for the feedback `F1`
- **THEN** both SHALL call the same `deny_message` function, and the ctl payload SHALL differ only by the caller-kind prefix inside the feedback

#### Scenario: Released review

- **GIVEN** the registration was released by `Stop`
- **WHEN** `plan.approve` runs
- **THEN** the error reason SHALL be `no_pending_review` and no FIFO SHALL be opened

#### Scenario: Ctl sees the plan the hook stored

- **GIVEN** a plan review stored by the hook for Nergal session `N1` whose Claude Code session id is `C1`
- **WHEN** an agent runs `plan.save session_id=N1 content="# X"` and then `plan.get session_id=N1`
- **THEN** `plan.get` SHALL return `# X`, and no entry SHALL exist under `C1`

#### Scenario: Loading another plan keeps the review plan

- **GIVEN** the hook stored plan A for review under `N1`
- **WHEN** `load_plan` for `N1` loads plan B
- **THEN** the review of `N1` SHALL still address plan A
