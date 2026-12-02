import type { LaunchQueue } from "@/lib/launchQueue";

export interface AgentStatusSignal {
  session_id?: string | null;
}

export function settleOnAgentStatus(_queue: Pick<LaunchQueue, "settled">, _status: AgentStatusSignal): void {}
