import type { LaunchQueue } from "@/lib/launchQueue";

export interface AgentHookSignal {
  event_type: string;
  nergal_session_id?: string | null;
}

// The attach snapshot already holds the shell prompt, so terminal output cannot
// tell that the agent booted; its own SessionStart hook can.
export function settleOnAgentReady(queue: Pick<LaunchQueue, "settled">, event: AgentHookSignal): void {
  if (event.event_type !== "session_start" || !event.nergal_session_id) return;
  queue.settled(event.nergal_session_id);
}
