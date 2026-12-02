import type { LaunchQueue } from "@/lib/launchQueue";

export interface AgentHookSignal {
  event_type: string;
  nergal_session_id?: string | null;
}

export function settleOnAgentReady(_queue: Pick<LaunchQueue, "settled">, _event: AgentHookSignal): void {}
