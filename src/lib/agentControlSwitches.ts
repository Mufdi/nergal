import type { AgentControlConfig } from "@/lib/types";

export function freeModeDisabled(state: AgentControlConfig): boolean {
  return !state.enabled;
}

/** Mirrors `AgentControlConfig::after_set` so the optimistic UI matches what the backend stores. */
export function nextAgentControl(previous: AgentControlConfig, patch: Partial<AgentControlConfig>): AgentControlConfig {
  const enabled = patch.enabled ?? previous.enabled;
  const carried = previous.free_mode && enabled && previous.enabled;
  return { enabled, free_mode: patch.free_mode ?? carried };
}
