export interface PanelFlags {
  planAvailable: boolean;
  obsidianEnabled: boolean;
  clickupConfigured: boolean;
  linearConfigured: boolean;
  crossSessionEnabled: boolean;
  agentControlEnabled: boolean;
}

export const PANEL_BUTTON_TYPES = [
  "plan",
  "file",
  "diff",
  "spec",
  "git",
  "browser",
  "artifacts",
  "obsidiannote",
  "clickup",
  "linear",
  "crosssession",
  "agentactivity",
] as const;

export type PanelButtonType = (typeof PANEL_BUTTON_TYPES)[number];

export function visiblePanelButtonTypes(flags: PanelFlags): PanelButtonType[] {
  return PANEL_BUTTON_TYPES.filter((t) => {
    if (t === "plan") return flags.planAvailable;
    if (t === "obsidiannote") return flags.obsidianEnabled;
    if (t === "clickup") return flags.clickupConfigured;
    if (t === "linear") return flags.linearConfigured;
    if (t === "crosssession") return flags.crossSessionEnabled;
    if (t === "agentactivity") return flags.agentControlEnabled;
    return true;
  });
}
