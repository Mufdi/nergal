import { describe, it, expect } from "vitest";
import {
  SYMBOLS_FONT_FAMILY,
  TERM_FONT,
  withSymbolsFallback,
} from "@/components/terminal/theme";
import globalsCss from "@/styles/globals.css?raw";

describe("withSymbolsFallback", () => {
  it("exports the family name", () => {
    expect(SYMBOLS_FONT_FAMILY).toBe("Symbols Nerd Font Mono");
  });

  it("inserts the symbols font right before a trailing generic family", () => {
    expect(withSymbolsFallback("'JetBrains Mono', monospace")).toBe(
      `'JetBrains Mono', "Symbols Nerd Font Mono", monospace`,
    );
  });

  it("appends the symbols font when there is no generic family", () => {
    expect(withSymbolsFallback("'JetBrains Mono'")).toBe(`'JetBrains Mono', "Symbols Nerd Font Mono"`);
  });

  it("is idempotent", () => {
    const once = withSymbolsFallback("'JetBrains Mono', monospace");
    expect(withSymbolsFallback(once)).toBe(once);
    expect(once.split("Symbols Nerd Font Mono")).toHaveLength(2);
  });

  it("is part of the default terminal font stack", () => {
    expect(TERM_FONT.family).toContain("Symbols Nerd Font Mono");
  });
});

describe("Symbols Nerd Font Mono @font-face", () => {
  const block = globalsCss
    .split("@font-face")
    .find((b) => b.includes('"Symbols Nerd Font Mono"') || b.includes("'Symbols Nerd Font Mono'"));

  it("is declared", () => {
    expect(block).toBeDefined();
  });

  it("loads a woff2 from assets/fonts", () => {
    expect(block).toMatch(/assets\/fonts\/[^)"']+\.woff2/);
  });

  it("covers the Private Use Area", () => {
    expect(block).toMatch(/unicode-range:[^;]*U\+E000-F8FF/i);
  });
});
