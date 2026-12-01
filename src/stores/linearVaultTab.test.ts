import { describe, expect, it } from "vitest";
import { vaultIssueTab } from "./linearVaultTab";

const target = { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" };

describe("vaultIssueTab", () => {
  it("describes a linear-vault-issue tab carrying its target", () => {
    const tab = vaultIssueTab(target, "Skills browser integrado");
    expect(tab.type).toBe("linear-vault-issue");
    expect(tab.data).toEqual(target);
    expect(tab.id).not.toBe("");
  });

  it("labels the tab with the issue id", () => {
    expect(vaultIssueTab(target, "Skills browser integrado").label).toContain("FRI-469");
  });

  it("gives the same tab id for the same target", () => {
    expect(vaultIssueTab({ ...target }, "Renamed title").id).toBe(vaultIssueTab(target, "Old title").id);
  });

  it.each([
    ["workspace", { workspaceId: "w2" }],
    ["project dir", { projectDir: "Other" }],
    ["issue id", { id: "FRI-470" }],
  ])("gives a different tab id for a different %s", (_name, patch) => {
    expect(vaultIssueTab({ ...target, ...patch }, "t").id).not.toBe(vaultIssueTab(target, "t").id);
  });
});
