export interface PaneLabel {
  visible: boolean;
  text: string;
  tone: "primary" | "muted";
}

export function paneLabel(_args: {
  text: string | null;
  frameDrawn: boolean;
  accent: boolean;
}): PaneLabel {
  return { visible: false, text: "", tone: "muted" };
}
