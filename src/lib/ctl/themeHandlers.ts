import type { CustomTheme } from "@/lib/types";
import { THEMES, VISIBLE_THEMES } from "@/lib/themes";

export type ThemeSetPlan = { theme_mode: string } | { error: "unknown_theme" };

export interface ThemeListEntry {
  id: string;
  label: string;
  custom: boolean;
}

export function themeSetPlan(id: string, customs: CustomTheme[]): ThemeSetPlan {
  const known = THEMES.some((t) => t.id === id) || customs.some((t) => t.id === id);
  return known ? { theme_mode: id } : { error: "unknown_theme" };
}

export function themeList(current: string, customs: CustomTheme[]): { current: string; themes: ThemeListEntry[] } {
  return {
    current,
    themes: [
      ...VISIBLE_THEMES.map((t) => ({ id: t.id, label: t.label, custom: false })),
      ...customs.map((t) => ({ id: t.id, label: t.label, custom: true })),
    ],
  };
}
