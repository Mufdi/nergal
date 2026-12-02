// Codex and OpenCode return null: Codex is renamed by the backend through the paste path, and OpenCode
// only renames via a Ctrl+R modal that is unsafe to drive with injected keystrokes.
export function renameCommandFor(agentId: string): string | null {
  switch (agentId) {
    case "claude-code":
      return "/rename";
    case "pi":
      return "/name";
    case "codex":
    case "opencode":
    default:
      return null;
  }
}
