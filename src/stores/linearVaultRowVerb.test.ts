import { describe, expect, it } from "vitest";
import { resolveVaultRowVerb } from "./linearVaultRow";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };
const base = {
  code: "KeyT",
  mods: NO_MODS,
  inField: false,
  zoneActive: true,
  selectedVaultId: "FRI-469" as string | null,
};

describe("resolveVaultRowVerb", () => {
  it("T on a selected vault row opens it as a tab", () => {
    expect(resolveVaultRowVerb(base)).toEqual({ action: "open-tab", id: "FRI-469" });
  });

  it("O on a selected vault row opens the note in Obsidian", () => {
    expect(resolveVaultRowVerb({ ...base, code: "KeyO" })).toEqual({
      action: "open-in-obsidian",
      id: "FRI-469",
    });
  });

  it.each(["KeyT", "KeyO"])("%s on a Linear row does nothing", (code) => {
    expect(resolveVaultRowVerb({ ...base, code, selectedVaultId: null })).toBeNull();
  });

  it.each(["KeyT", "KeyO"])("%s while typing does nothing", (code) => {
    expect(resolveVaultRowVerb({ ...base, code, inField: true })).toBeNull();
  });

  it.each(["KeyT", "KeyO"])("%s with the zone inactive does nothing", (code) => {
    expect(resolveVaultRowVerb({ ...base, code, zoneActive: false })).toBeNull();
  });

  it.each(["ctrl", "alt", "meta", "shift"] as const)("%s modifier blocks T and O", (mod) => {
    const mods = { ...NO_MODS, [mod]: true };
    expect(resolveVaultRowVerb({ ...base, mods })).toBeNull();
    expect(resolveVaultRowVerb({ ...base, code: "KeyO", mods })).toBeNull();
  });

  it.each(["KeyS", "KeyP", "KeyM", "Enter"])("%s is not a vault row verb", (code) => {
    expect(resolveVaultRowVerb({ ...base, code })).toBeNull();
  });
});
