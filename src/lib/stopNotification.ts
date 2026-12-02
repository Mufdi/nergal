export function stopNotificationTitle(agentId: string | undefined): string {
  return agentId === "codex" ? "Codex stopped" : "Claude stopped";
}
