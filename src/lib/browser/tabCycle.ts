export type TabCycleTarget = "quake" | "browser" | "panel" | "session";

export function tabCycleTarget(
  zone: string,
  focusInBrowserChrome: boolean,
  browserTabCount: number,
): TabCycleTarget {
  if (zone === "quake") return "quake";
  if (zone === "panel") return focusInBrowserChrome && browserTabCount > 1 ? "browser" : "panel";
  return "session";
}
