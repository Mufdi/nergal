// Default colors and font settings for the canvas terminal renderer.
import { readAnsiTokens } from "./ansiPalette";

/// Mutable so a theme switch can repoint `background`, `foreground`, and
/// `cursorAccent` to the active CSS tokens without forcing every consumer
/// to re-import. Cursor stays the orange brand; the selection uses a neutral
/// blue (standard text-selection look) so highlighted text reads clearly.
export const TERM_THEME = {
  background: "#0a0a0b",
  foreground: "#ededef",
  cursor: "#f97316",
  cursorAccent: "#0a0a0b",
  selectionBackground: "rgba(80, 130, 245, 0.35)",
  findMatchBackground: "rgba(250, 204, 21, 0.28)",
  findCurrentBackground: "rgba(249, 115, 22, 0.55)",
  ansi: [] as string[],
};

/// Re-read `--terminal-surface`, `--terminal-foreground`, the 16
/// `--terminal-ansi-N` tokens and `--theme-font-terminal` from the document
/// root and update [`TERM_THEME`] + [`TERM_FONT`] in place. Call once at module load and again whenever
/// `data-theme` flips so the canvas tracks the active theme.
/// Falls back silently when tokens are empty (e.g. headless tests).
export function refreshTermTheme(): void {
  if (typeof window === "undefined" || typeof document === "undefined") return;
  const cs = getComputedStyle(document.documentElement);
  const surface = cs.getPropertyValue("--terminal-surface").trim();
  const fg = cs.getPropertyValue("--terminal-foreground").trim();
  const fontFamily = cs.getPropertyValue("--theme-font-terminal").trim();
  if (surface) {
    TERM_THEME.background = surface;
    TERM_THEME.cursorAccent = surface;
  }
  if (fg) TERM_THEME.foreground = fg;
  TERM_THEME.ansi = readAnsiTokens((name) => cs.getPropertyValue(name));
  if (fontFamily) TERM_FONT.family = terminalFontStack(fontFamily);
}

export const SYMBOLS_FONT_FAMILY = "Symbols Nerd Font Mono";

const GENERIC_FAMILIES = new Set(["monospace", "sans-serif", "serif", "system-ui", "ui-monospace"]);

export function withSymbolsFallback(stack: string): string {
  if (stack.includes(SYMBOLS_FONT_FAMILY)) return stack;
  const parts = stack.split(",").map((s) => s.trim()).filter(Boolean);
  const quoted = `"${SYMBOLS_FONT_FAMILY}"`;
  const last = parts[parts.length - 1];
  if (last && GENERIC_FAMILIES.has(last.toLowerCase())) {
    return [...parts.slice(0, -1), quoted, last].join(", ");
  }
  return [...parts, quoted].join(", ");
}

const NERD_FONT_BASES: Record<string, string> = {
  "jetbrains mono": "JetBrainsMono",
  "fira code": "FiraCode",
  "cascadia code": "CaskaydiaCove",
  "cascadia mono": "CaskaydiaMono",
};

const unquote = (family: string) => family.trim().replace(/^["']|["']$/g, "");

export function nerdFontVariants(family: string): string[] {
  const base = NERD_FONT_BASES[unquote(family).toLowerCase()];
  if (!base) return [];
  return [`${base} Nerd Font Mono`, `${base} NFM`];
}

export function terminalFontStack(stack: string): string {
  const parts = stack.split(",").map((s) => s.trim()).filter(Boolean);
  const present = new Set(parts.map((p) => unquote(p).toLowerCase()));
  const expanded: string[] = [];
  for (const part of parts) {
    expanded.push(part);
    for (const variant of nerdFontVariants(part)) {
      if (!present.has(variant.toLowerCase())) expanded.push(`"${variant}"`);
    }
  }
  return withSymbolsFallback(expanded.join(", "));
}

/// Mutable so a theme switch can repoint the font family. The atlas keys
/// glyphs by `(ch, fg, …)` AND captures the family at creation time —
/// changing the family requires recreating the atlas (handled in
/// terminalService's MutationObserver).
export const TERM_FONT = {
  family: terminalFontStack("'JetBrains Mono', 'Fira Code', 'Cascadia Code', monospace"),
  size: 13,
  /// Line-height multiplier applied to the base size. Gives a tiny bit of
  /// breathing room so adjacent lines don't visually touch.
  lineHeight: 1.25,
};

export function rgbaToCss(rgba: [number, number, number, number] | null, fallback: string): string {
  if (!rgba) return fallback;
  const [r, g, b, a] = rgba;
  if (a === 255) return `rgb(${r}, ${g}, ${b})`;
  return `rgba(${r}, ${g}, ${b}, ${(a / 255).toFixed(3)})`;
}
