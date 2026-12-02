export function isOnScreen(args: {
  regionHidden: boolean;
  displayed: boolean;
  region: "center" | "quake";
  isActiveQuakeKey: boolean;
  assignedToPane: boolean;
}): boolean {
  if (args.regionHidden || !args.displayed) return false;
  return args.region === "quake" ? args.isActiveQuakeKey : args.assignedToPane;
}
