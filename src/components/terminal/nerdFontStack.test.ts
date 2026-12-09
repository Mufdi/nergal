import { describe, it, expect } from "vitest";
import { nerdFontVariants, terminalFontStack, TERM_FONT } from "@/components/terminal/theme";
import { glyphFitScale } from "@/components/terminal/fontAtlas";

describe("nerdFontVariants", () => {
  it("maps JetBrains Mono to its patched names", () => {
    const v = nerdFontVariants("JetBrains Mono");
    expect(v).toContain("JetBrainsMono Nerd Font Mono");
    expect(v).toContain("JetBrainsMono NFM");
  });

  it("accepts quoted families", () => {
    expect(nerdFontVariants('"JetBrains Mono"')).toContain("JetBrainsMono Nerd Font Mono");
    expect(nerdFontVariants("'Fira Code'")).toContain("FiraCode Nerd Font Mono");
  });

  it("maps Fira Code and the Cascadia families", () => {
    expect(nerdFontVariants("Fira Code")).toContain("FiraCode Nerd Font Mono");
    expect(nerdFontVariants("Cascadia Code")).toContain("CaskaydiaCove Nerd Font Mono");
    expect(nerdFontVariants("Cascadia Mono")).toContain("CaskaydiaMono Nerd Font Mono");
  });

  it("returns nothing for already patched, generic and symbols families", () => {
    expect(nerdFontVariants("JetBrainsMono Nerd Font Mono")).toEqual([]);
    expect(nerdFontVariants("JetBrainsMono NFM")).toEqual([]);
    expect(nerdFontVariants("monospace")).toEqual([]);
    expect(nerdFontVariants("ui-monospace")).toEqual([]);
    expect(nerdFontVariants("Symbols Nerd Font Mono")).toEqual([]);
  });
});

describe("terminalFontStack", () => {
  const base = '"JetBrains Mono", "Fira Code", monospace';

  it("places variants after their family and symbols before the generic", () => {
    const s = terminalFontStack(base);
    const at = (n: string) => s.indexOf(n);
    expect(at("JetBrainsMono Nerd Font Mono")).toBeGreaterThan(-1);
    expect(at("JetBrains Mono")).toBeLessThan(at("JetBrainsMono Nerd Font Mono"));
    expect(at("JetBrainsMono Nerd Font Mono")).toBeLessThan(at("Fira Code"));
    expect(at("Fira Code")).toBeLessThan(at("FiraCode Nerd Font Mono"));
    expect(at("FiraCode Nerd Font Mono")).toBeLessThan(at("Symbols Nerd Font Mono"));
    expect(at("Symbols Nerd Font Mono")).toBeLessThan(at("monospace"));
  });

  it("quotes inserted variants", () => {
    expect(terminalFontStack(base)).toContain('"JetBrainsMono Nerd Font Mono"');
  });

  it("is idempotent", () => {
    const once = terminalFontStack(base);
    expect(terminalFontStack(once)).toBe(once);
  });
});

describe("TERM_FONT.family default", () => {
  it("puts the patched system font before the bundled symbols font", () => {
    const f = TERM_FONT.family;
    expect(f.indexOf("JetBrainsMono Nerd Font Mono")).toBeGreaterThan(-1);
    expect(f.indexOf("JetBrainsMono Nerd Font Mono")).toBeLessThan(f.indexOf("Symbols Nerd Font Mono"));
  });
});

describe("glyphFitScale", () => {
  it("leaves glyphs within 5% of the cell untouched", () => {
    expect(glyphFitScale(8, 8)).toBe(1);
    expect(glyphFitScale(8.3, 8)).toBe(1);
    expect(glyphFitScale(0, 8)).toBe(1);
  });

  it("shrinks wider glyphs to fit the cell", () => {
    expect(glyphFitScale(16, 8)).toBe(0.5);
  });
});
