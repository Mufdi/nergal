Linear: FRI-795

## Why

Agents stop at 8 worktrees per workspace, a limit nobody chose. The user works with more than 8 worktrees and wants that limit gone. The user decided it on 2026-12-27.

## Scope

- With no cap configured, the number of worktrees never stops an agent.
- `agent_spawned_worktrees.soft_worktree_cap` above 0 stays a cap that the user chose. The value `0` means no cap.
- The cap refusal tells the caller how to raise the cap or remove it.
- The refusal for an unreadable worktree list no longer mentions a limit.

## Non-goals

- The other limits do not change: 2 GiB of free disk, 6 requests in 60 seconds per caller, 2 builds in flight per caller and 10 auto-approved sessions.
- No control for the cap is added to Settings.
- The worktree gate keeps its warning, which shows only for a cap above 0.

## Decisions

- `0` means no cap. The alternative was a higher default, such as 50. That keeps a limit nobody chose, so it was discarded.
- An unreadable worktree list still refuses the call, with or without a cap. A repository where git cannot list worktrees cannot build one either.
- A change of the cap still asks the user, in both directions. Without that rule an agent could remove the cap that stops it.

## Capabilities

Modified: `agent-control` (requirements "Settings commands" and "Create a worktree session with its first prompt") and `agent-spawned-worktrees` (requirement "Auto-approval under agent control").

Ceremony: quick-fix.

## Risk

risk_tier: medium — it relaxes a resource limit on what agents start without a human. The disk, rate, in-flight and auto-approval limits still bound that, and it adds no input, permission, lock or stored field. The words `api_key`, `bypass` and `startup_command` appear only in requirement text that is copied without changes; the change does not touch secrets or permissions.
