import { describe, expect, it } from "vitest";
import { hintAriaLabel } from "@/lib/panelHints";
import { LINEAR_VERBS } from "@/lib/linearVerbs";
import { linearHints } from "@/lib/linearHints";
import { resolveVaultToggle } from "@/stores/linearVaultKey";
import linearPanelSrc from "@/components/linear/LinearPanel.tsx?raw";
import vaultRowSrc from "@/components/linear/VaultIssueRow.tsx?raw";
import clickupPanelSrc from "@/components/clickup/ClickUpPanel.tsx?raw";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };

describe("nav-selected row actions guard", () => {
  it.each([
    ["LinearPanel.tsx", linearPanelSrc],
    ["VaultIssueRow.tsx", vaultRowSrc],
    ["ClickUpPanel.tsx", clickupPanelSrc],
  ])("%s does not reveal row actions on the keyboard cursor", (_name, source) => {
    expect(source).not.toContain("group-data-[nav-selected=true]:flex");
  });
});

describe("linearHints vault switch", () => {
  it("flags the O verb as vault-only in the verb map", () => {
    expect(LINEAR_VERBS.find((v) => v.code === "KeyO")?.vaultOnly).toBe(true);
  });

  it("ends with the vault hint then an Obsidian O hint when showVault is true", () => {
    const hints = linearHints({ showVault: true });
    const [vault, open] = hints.slice(-2);
    expect(vault.keys).toEqual(["v"]);
    expect(open.keys).toEqual(["o"]);
    expect(open.label).toMatch(/obsidian/i);
  });

  it.each([undefined, { showVault: false }])("has no O hint for %j", (opts) => {
    const hints = opts === undefined ? linearHints() : linearHints(opts);
    expect(hints.some((h) => h.keys.join("") === "o")).toBe(false);
  });
});

describe("vault hint matches the handler", () => {
  it("builds a KeyV event from the hint key that the toggle accepts", () => {
    const vault = linearHints().find((h) => h.label.toLowerCase().includes("vault"));
    expect(vault).toBeDefined();
    const code = "Key" + vault!.keys[0].toUpperCase();
    expect(resolveVaultToggle({ code, mods: NO_MODS, inField: false, inLinearZone: true })).toBe(true);
  });
});

describe("hintAriaLabel", () => {
  it("contains the uppercase key and the label", () => {
    const text = hintAriaLabel({ keys: ["t"], label: "tab" });
    expect(text).toContain("T");
    expect(text).toContain("tab");
  });
});
