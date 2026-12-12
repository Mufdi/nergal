import { describe, expect, it } from "vitest";
import css from "../styles/globals.css?raw";
import { resolveThemeSnapshot } from "./themes";
import type { CustomTheme } from "./types";

const TOKEN = /--terminal-ansi-(\d+)\s*:/g;

function blockBody(source: string, openBraceIndex: number): string {
  let depth = 0;
  for (let i = openBraceIndex; i < source.length; i++) {
    if (source[i] === "{") depth++;
    if (source[i] === "}" && --depth === 0) return source.slice(openBraceIndex + 1, i);
  }
  return source.slice(openBraceIndex + 1);
}

function tokenIndicesBySelector(selector: RegExp): Map<string, Set<number>> {
  const result = new Map<string, Set<number>>();
  const re = new RegExp(selector.source, "gm");
  for (const match of css.matchAll(re)) {
    const key = match[1] ?? "default";
    const body = blockBody(css, (match.index ?? 0) + match[0].length - 1);
    const indices = result.get(key) ?? new Set<number>();
    for (const t of body.matchAll(TOKEN)) indices.add(Number(t[1]));
    result.set(key, indices);
  }
  return result;
}

const themeBlocks = tokenIndicesBySelector(/^:root\[data-theme="([^"]+)"\]\s*\{/);
const defaultBlock = tokenIndicesBySelector(/^:root\s*\{/).get("default");

describe("terminal ANSI theme tokens", () => {
  it("defines all 16 tokens in the default block and in v1-light", () => {
    expect(defaultBlock?.size).toBe(16);
    expect(themeBlocks.get("v1-light")?.size).toBe(16);
  });

  it("never defines a partial set in a theme block", () => {
    const partial = [...themeBlocks]
      .filter(([, indices]) => indices.size > 0 && indices.size < 16)
      .map(([theme]) => theme);
    expect(partial).toEqual([]);
  });

  it("overrides the palette in dracula, monokai and tokyo-night", () => {
    for (const theme of ["v9-dracula", "v10-monokai", "v11-tokyo-night"]) {
      expect(themeBlocks.get(theme)?.size, theme).toBe(16);
    }
  });
});

describe("resolveThemeSnapshot", () => {
  it("makes a custom theme inherit the base palette through data-theme", () => {
    const custom: CustomTheme = {
      id: "custom-1",
      label: "Mine",
      base_id: "v1-light",
      primary: "#ff0000",
      fonts: { interface: "a", terminal: "b", markdown: "c" },
    };
    const snapshot = resolveThemeSnapshot("custom-1", [custom]);
    expect(snapshot.base).toBe("v1-light");
    expect(snapshot.id).toBe("custom-1");
    expect(snapshot.primary).toBe("#ff0000");
  });
});
