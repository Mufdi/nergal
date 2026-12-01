import { describe, expect, it, vi } from "vitest";
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: vi.fn() }));

import { mergeVaultRows, type VaultIssueView } from "./linear";
import { vaultRowAttributes } from "./linearVaultRow";

const note: VaultIssueView = {
  id: "FRI-469",
  title: "Skills browser integrado",
  projectDir: "Nergal",
  labels: ["Feature"],
  hash: "h",
};

describe("vaultRowAttributes", () => {
  const [row] = mergeVaultRows({
    mirrorIssues: [],
    mirrorProjects: [],
    vault: [note],
    groupBy: "state",
    labelFilter: new Set(),
    projectFilter: null,
  });

  it("marks the row as a vault row and a nav item", () => {
    const attrs = vaultRowAttributes(row);
    expect(attrs["data-vault-issue-id"]).toBe("FRI-469");
    expect(attrs["data-nav-item"]).toBeDefined();
  });

  it("never carries data-issue-id, so no Linear verb can resolve the row", () => {
    expect(Object.keys(vaultRowAttributes(row))).not.toContain("data-issue-id");
  });
});
