import { describe, expect, it } from "vitest";
import { resolveVaultToggle } from "./linearVaultKey";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };
const base = { code: "KeyV", mods: NO_MODS, inField: false, inLinearZone: true };

describe("resolveVaultToggle", () => {
  it("accepts a bare V inside the linear zone", () => {
    expect(resolveVaultToggle(base)).toBe(true);
  });

  it.each(["ctrl", "alt", "meta", "shift"] as const)("ignores V with %s held", (mod) => {
    expect(resolveVaultToggle({ ...base, mods: { ...NO_MODS, [mod]: true } })).toBe(false);
  });

  it("ignores V typed into an input, textarea or editor", () => {
    expect(resolveVaultToggle({ ...base, inField: true })).toBe(false);
  });

  it("ignores V outside the linear zone", () => {
    expect(resolveVaultToggle({ ...base, inLinearZone: false })).toBe(false);
  });

  it("ignores other keys", () => {
    expect(resolveVaultToggle({ ...base, code: "KeyH" })).toBe(false);
  });
});
