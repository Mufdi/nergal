import type { LaunchQueue } from "@/lib/launchQueue";

export interface AgentStatusSignal {
  session_id?: string | null;
}

// Codex emits no SessionStart hook, so its first status update is the only
// signal that the agent booted.
export function settleOnAgentStatus(queue: Pick<LaunchQueue, "settled">, status: AgentStatusSignal): void {
  if (!status.session_id) return;
  queue.settled(status.session_id);
}
