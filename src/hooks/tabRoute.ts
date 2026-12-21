export type TabRoute = "terminal" | "quake" | "native" | "consume";

export const NATIVE_TAB_ATTR = "data-native-tab";

export function tabRoute(_target: Element | null): TabRoute {
  return "consume";
}
