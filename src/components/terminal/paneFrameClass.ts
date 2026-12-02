export function paneShowsAccent(args: {
  focused: boolean;
  zoneFocused: boolean;
  pulseEnabled: boolean;
  pulsing: boolean;
}): boolean {
  return args.focused && args.zoneFocused && (args.pulseEnabled ? args.pulsing : true);
}

export function paneFrameDrawn(multiPane: boolean, fullscreen: boolean): boolean {
  return !(fullscreen && !multiPane);
}

export function paneFrameClass(args: {
  focused: boolean;
  zoneFocused: boolean;
  pulseEnabled: boolean;
  pulsing: boolean;
  multiPane: boolean;
  fullscreen: boolean;
}): string {
  const base = "overflow-hidden bg-terminal-surface";
  if (!paneFrameDrawn(args.multiPane, args.fullscreen)) return base;
  const border = paneShowsAccent(args) ? "border-primary" : "border-border";
  return `rounded-lg border-2 ${border} px-2 pb-2 pt-4 nergal-panel-focus ${base}`;
}
