import { describe, expect, it } from "vitest";
import { vaultNavAction } from "./linearVaultDetailKeys";

const full = { editable: true, inTab: false };

describe("vaultNavAction", () => {
  it("maps the toolbar keys to their actions", () => {
    expect(vaultNavAction("open-tab", full)).toBe("open-tab");
    expect(vaultNavAction("obsidian", full)).toBe("open-in-obsidian");
  });

  it("enters edit mode only for an editable note", () => {
    expect(vaultNavAction("edit", full)).toBe("enter-edit");
    expect(vaultNavAction("edit", { editable: false, inTab: false })).toBe("none");
  });

  it("does not open a tab from inside a tab", () => {
    expect(vaultNavAction("open-tab", { editable: true, inTab: true })).toBe("none");
  });

  it("ignores unknown keys", () => {
    expect(vaultNavAction("nope", full)).toBe("none");
  });
});
