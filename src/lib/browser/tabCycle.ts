export type TabCycleTarget = "quake" | "browser" | "panel" | "session";

export function tabCycleTarget(
  zone: string,
  _focusInBrowserChrome: boolean,
  _browserTabCount: number,
): TabCycleTarget {
  if (zone === "quake") return "quake";
  if (zone === "panel") return "panel";
  return "session";
}
