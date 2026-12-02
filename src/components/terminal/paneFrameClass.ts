export function paneFrameClass(args: {
  focused: boolean;
  zoneFocused: boolean;
  pulseEnabled: boolean;
  pulsing: boolean;
  multiPane: boolean;
  fullscreen: boolean;
}): string {
  const base = "overflow-hidden bg-terminal-surface";
  if (args.fullscreen && !args.multiPane) return base;
  const showAccent =
    args.focused && args.zoneFocused && (args.pulseEnabled ? args.pulsing : true);
  const border = showAccent ? "border-primary" : "border-border";
  return `rounded-lg border-2 ${border} p-2 nergal-panel-focus ${base}`;
}
