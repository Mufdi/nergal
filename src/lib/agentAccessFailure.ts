const MAX_REASON = 160;

const TITLES = {
  toggle: "Agent access was not changed",
  stop: "The agent could not be stopped",
} as const;

export type AgentAccessAction = keyof typeof TITLES;

function reasonOf(error: unknown): string {
  const text = error instanceof Error ? error.message : typeof error === "string" ? error : "";
  return text.trim().slice(0, MAX_REASON);
}

export function agentAccessFailureNotice(
  action: AgentAccessAction,
  error: unknown,
): { title: string; description: string } {
  return { title: TITLES[action], description: reasonOf(error) || "Try again." };
}
