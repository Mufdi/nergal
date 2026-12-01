import { describe, expect, it } from "vitest";
import { linearVerbsBlocked, panelListKeysActive, resolveVaultToggle } from "./linearVaultKey";
import { resolveLinearTabVerb } from "./linearTabVerb";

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

describe("panelListKeysActive", () => {
  const open = { zenOpen: false, detailOpen: false, vaultDetailOpen: false };

  it("is active with nothing overlaying the list", () => {
    expect(panelListKeysActive(open)).toBe(true);
  });

  it.each(["zenOpen", "detailOpen", "vaultDetailOpen"] as const)("is off while %s", (flag) => {
    expect(panelListKeysActive({ ...open, [flag]: true })).toBe(false);
  });
});

describe("linearVerbsBlocked", () => {
  it("blocks the Linear verbs only while the vault detail is open", () => {
    expect(linearVerbsBlocked({ vaultDetailOpen: true })).toBe(true);
    expect(linearVerbsBlocked({ vaultDetailOpen: false })).toBe(false);
  });
});

describe("Linear verbs on a vault row", () => {
  it("T resolves to nothing when the only selected row is a vault row", () => {
    expect(
      resolveLinearTabVerb({
        code: "KeyT",
        mods: NO_MODS,
        inField: false,
        inLinearZone: true,
        inPanelZone: true,
        detailIssueId: null,
        selectedRowId: null,
      }),
    ).toBeNull();
  });
});
