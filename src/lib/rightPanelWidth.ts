export function defaultRightPanelSizes(sidebarPct: number): { center: number; right: number } {
  const useful = 100 - sidebarPct;
  return { center: (useful * 2) / 3, right: useful / 3 };
}
