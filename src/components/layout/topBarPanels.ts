export interface PanelFlags {
  planAvailable: boolean;
  obsidianEnabled: boolean;
  clickupConfigured: boolean;
  linearConfigured: boolean;
  crossSessionEnabled: boolean;
  agentControlEnabled: boolean;
}

export function visiblePanelButtonTypes(flags: PanelFlags): string[] {
  const types = ["plan", "file", "diff", "spec", "git", "browser", "obsidiannote", "clickup", "linear", "crosssession", "agentactivity"];
  return types.filter((t) => {
    if (t === "plan") return flags.planAvailable;
    if (t === "obsidiannote") return flags.obsidianEnabled;
    if (t === "clickup") return flags.clickupConfigured;
    if (t === "linear") return flags.linearConfigured;
    if (t === "crosssession") return flags.crossSessionEnabled;
    if (t === "agentactivity") return flags.agentControlEnabled;
    return true;
  });
}
