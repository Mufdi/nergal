export function renameCommandFor(agentId: string): string | null {
  switch (agentId) {
    case "claude-code":
    case "codex":
      return "/rename";
    case "pi":
      return "/name";
    case "opencode":
    default:
      return null;
  }
}
