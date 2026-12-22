import { describe, expect, it } from "vitest";
import { readAnsiPalette, readAnsiTokens } from "./ansiPalette";

const HEX_16 = Array.from({ length: 16 }, (_, i) => `#${i.toString(16).repeat(6)}`);

describe("readAnsiPalette", () => {
  it("returns 16 triples when every token parses", () => {
    const palette = readAnsiPalette(HEX_16);
    expect(palette).toHaveLength(16);
    expect(palette?.[0]).toEqual([0, 0, 0]);
    expect(palette?.[10]).toEqual([0xaa, 0xaa, 0xaa]);
  });

  it("Colors are normalized before they are sent", () => {
    const values = [...HEX_16];
    values[1] = "#fff";
    values[2] = "#FFFFFF";
    values[3] = "rgb(255, 255, 255)";
    const palette = readAnsiPalette(values);
    expect(palette?.[1]).toEqual([255, 255, 255]);
    expect(palette?.[2]).toEqual([255, 255, 255]);
    expect(palette?.[3]).toEqual([255, 255, 255]);

    values[4] = "not-a-color";
    expect(readAnsiPalette(values)).toBeNull();
  });

  it.each([
    ["an empty token", (v: string[]) => ((v[5] = ""), v)],
    ["an unparseable token", (v: string[]) => ((v[9] = "not-a-color"), v)],
    ["fewer than 16 tokens", (v: string[]) => v.slice(0, 15)],
  ])("returns null for %s", (_name, mutate) => {
    expect(readAnsiPalette(mutate([...HEX_16]))).toBeNull();
  });
});

describe("readAnsiTokens", () => {
  it("Missing token falls back", () => {
    const full = (name: string) => `value-of${name}`;
    const first = readAnsiTokens(full);
    expect(first).toHaveLength(16);
    expect(first[5]).toBe("value-of--terminal-ansi-5");

    const missing5 = (name: string) => (name === "--terminal-ansi-5" ? "" : full(name));
    const second = readAnsiTokens(missing5);
    expect(second).toHaveLength(16);
    expect(second[5]).toBe("");
    expect(second[6]).toBe("value-of--terminal-ansi-6");
    expect(readAnsiPalette(second)).toBeNull();
  });
});
