import type { CustomTheme } from "@/lib/types";

export type ThemeSetPlan = { theme_mode: string } | { error: "unknown_theme" };

export interface ThemeListEntry {
  id: string;
  label: string;
  custom: boolean;
}

export function themeSetPlan(_id: string, _customs: CustomTheme[]): ThemeSetPlan {
  throw new Error("not implemented");
}

export function themeList(_current: string, _customs: CustomTheme[]): { current: string; themes: ThemeListEntry[] } {
  throw new Error("not implemented");
}
