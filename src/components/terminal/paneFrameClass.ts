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

export function paneShowsAccent(_args: {
  focused: boolean;
  zoneFocused: boolean;
  pulseEnabled: boolean;
  pulsing: boolean;
}): boolean {
  return false;
}

export function paneFrameDrawn(_multiPane: boolean, _fullscreen: boolean): boolean {
  return false;
}
