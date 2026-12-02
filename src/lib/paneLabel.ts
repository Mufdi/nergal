export interface PaneLabel {
  visible: boolean;
  text: string;
  tone: "primary" | "muted";
}

export function paneLabel(args: {
  text: string | null;
  frameDrawn: boolean;
  accent: boolean;
}): PaneLabel {
  return {
    visible: args.frameDrawn && !!args.text,
    text: args.text ?? "",
    tone: args.accent ? "primary" : "muted",
  };
}
