import { describe, expect, it } from "vitest";
import css from "../styles/globals.css?raw";
import { resolveThemeSnapshot } from "./themes";
import type { CustomTheme } from "./types";

function ansiTokens(selector: string): Map<number, string> {
  const start = css.indexOf(selector);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  const open = css.indexOf("{", start);
  let depth = 0;
  let end = open;
  for (let i = open; i < css.length; i++) {
    if (css[i] === "{") depth++;
    if (css[i] === "}" && --depth === 0) {
      end = i;
      break;
    }
  }
  const tokens = new Map<number, string>();
  for (const m of css.slice(open, end).matchAll(/--terminal-ansi-(\d+)\s*:\s*([^;]+);/g)) {
    tokens.set(Number(m[1]), m[2].trim());
  }
  return tokens;
}

describe("custom theme palette", () => {
  it("resolves to the base theme data-theme whose ANSI tokens are the v1-light palette", () => {
    const custom: CustomTheme = {
      id: "custom-1",
      label: "Mine",
      base_id: "v1-light",
      primary: "#ff0000",
      fonts: { interface: "a", terminal: "b", markdown: "c" },
    };
    const snapshot = resolveThemeSnapshot("custom-1", [custom]);
    const palette = ansiTokens(`:root[data-theme="${snapshot.base}"]`);
    const light = ansiTokens(':root[data-theme="v1-light"]');
    expect(palette.size).toBe(16);
    expect([...palette]).toEqual([...light]);
  });
});
