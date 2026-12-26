// The terminal service imports these at load: stores/textSize.ts reaches back into it through
// stores/quake.ts, so its atoms would not exist yet.
import { atom } from "jotai";
import { configAtom } from "@/stores/config";

export type TextSurface = "terminal" | "panel";

export interface SizeLimits {
  key: "terminal_font_size" | "panel_text_scale";
  fallback: number;
  min: number;
  max: number;
  step: number;
}

export const TEXT_SIZES: Record<TextSurface, SizeLimits> = {
  terminal: { key: "terminal_font_size", fallback: 13, min: 8, max: 32, step: 1 },
  panel: { key: "panel_text_scale", fallback: 100, min: 80, max: 160, step: 10 },
};

export function clampSize({ fallback, min, max }: SizeLimits, value: number | undefined): number {
  return Math.min(max, Math.max(min, value ?? fallback));
}

export const terminalFontSizeAtom = atom((get) =>
  clampSize(TEXT_SIZES.terminal, get(configAtom).terminal_font_size),
);

export const panelTextScaleAtom = atom((get) => clampSize(TEXT_SIZES.panel, get(configAtom).panel_text_scale));
