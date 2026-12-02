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
  const visible = args.frameDrawn && !!args.text;
  return {
    visible,
    text: visible ? args.text ?? "" : "",
    tone: args.accent ? "primary" : "muted",
  };
}
