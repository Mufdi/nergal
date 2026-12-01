import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: vi.fn() }));

import { isGroupFolded, type FoldContext } from "@/lib/linearFold";
import { compareStates, stateFilterOptions } from "@/lib/linearStateOrder";
import { resolveLinearTabVerb } from "./linearTabVerb";
import { mergeVaultRows, type IssueView, type VaultIssueView } from "./linear";

function mirror(over: Partial<IssueView> = {}): IssueView {
  return {
    id: "2cec522a-f486-4f16-83ac-88697a064270",
    identifier: "FRI-637",
    teamId: "t1",
    title: "Live issue",
    priority: 0,
    stateId: "s-backlog",
    stateName: "Backlog",
    stateType: "backlog",
    stale: false,
    labels: [{ id: "lab-feature", name: "Feature" }],
    ...over,
  };
}

function note(over: Partial<VaultIssueView> = {}): VaultIssueView {
  return {
    id: "FRI-469",
    title: "Skills browser integrado",
    projectDir: "Nergal",
    project: "Nergal",
    linearStatus: "Backlog",
    linearStatusType: "backlog",
    labels: ["Feature"],
    hash: "h",
    ...over,
  };
}

const NO_FILTERS = { labelFilter: new Set<string>(), projectFilter: null as string | null };
const PROJECTS = [
  { id: "p-nergal", name: "Nergal" },
  { id: "p-other", name: "Other" },
];

function merge(
  vault: VaultIssueView[],
  over: Partial<Parameters<typeof mergeVaultRows>[0]> = {},
) {
  return mergeVaultRows({
    mirrorIssues: [mirror()],
    mirrorProjects: PROJECTS,
    vault,
    groupBy: "state",
    ...NO_FILTERS,
    ...over,
  });
}

describe("mergeVaultRows", () => {
  it("a live issue is not duplicated (mirror identifier vs vault id)", () => {
    const rows = merge([note({ id: "FRI-637" }), note({ id: "FRI-469" })]);
    expect(rows.map((r) => r.id)).toEqual(["FRI-469"]);
  });

  it("the default filters show the vault backlog, assignee or not", () => {
    const rows = merge([note({ assignee: undefined })]);
    expect(rows.map((r) => r.id)).toEqual(["FRI-469"]);
    expect(rows[0].title).toBe("Skills browser integrado");
    expect(rows[0].source).toBe("vault");
  });

  it("the label filter matches vault issues by label name", () => {
    const rows = merge(
      [note({ id: "FRI-469", labels: ["Feature"] }), note({ id: "FRI-470", labels: ["Bug"] })],
      { labelFilter: new Set(["lab-feature"]) },
    );
    expect(rows.map((r) => r.id)).toEqual(["FRI-469"]);
  });

  it("the project filter matches by project name in the project view", () => {
    const rows = merge(
      [note({ id: "FRI-469", project: "Nergal" }), note({ id: "FRI-470", project: "Other" })],
      { groupBy: "project", projectFilter: "p-nergal" },
    );
    expect(rows.map((r) => r.id)).toEqual(["FRI-469"]);
    expect(rows[0].groupKey).toBe("vault-state:Backlog");
  });

  it("state grouping joins the mirror group of the same normalized state name", () => {
    const rows = merge([note({ linearStatus: "backlog" })]);
    expect(rows[0].groupKey).toBe("state:s-backlog");
  });

  it("a vault-only state gets its own group carrying the state", () => {
    const rows = merge([note({ id: "FRI-600", linearStatus: "Shipped", linearStatusType: "completed" })]);
    expect(rows[0].groupKey).toBe("vault-state:Shipped");
    expect(rows[0].groupLabel).toBe("Shipped");
    expect(rows[0].stateName).toBe("Shipped");
    expect(rows[0].stateType).toBe("completed");
  });

  it("vault-only groups order through compareStates", () => {
    const rows = merge([
      note({ id: "FRI-600", linearStatus: "Shipped", linearStatusType: "completed" }),
      note({ id: "FRI-601", linearStatus: "Triage", linearStatusType: "triage" }),
      note({ id: "FRI-602", linearStatus: "Canceled", linearStatusType: "canceled" }),
    ]);
    const ordered = [...rows].sort(compareStates).map((r) => r.id);
    expect(ordered).toEqual(["FRI-601", "FRI-600", "FRI-602"]);
  });

  it("project grouping resolves the project name to the mirror project id", () => {
    const rows = merge(
      [note({ project: "Nergal" }), note({ id: "FRI-470", project: "Unknown" })],
      { groupBy: "project", mirrorIssues: [mirror({ projectId: "p-nergal", projectName: "Nergal" })] },
    );
    expect(rows.find((r) => r.id === "FRI-469")?.groupKey).toBe("project:p-nergal");
    expect(rows.find((r) => r.id === "FRI-470")?.groupKey).toBe("vault-project:Unknown");
  });

  it("assignee grouping uses the note's assignee or the unassigned group", () => {
    const rows = merge(
      [note({ assignee: "mufdidev" }), note({ id: "FRI-470", assignee: undefined })],
      { groupBy: "assignee" },
    );
    expect(rows.find((r) => r.id === "FRI-469")?.groupLabel).toBe("mufdidev");
    expect(rows.find((r) => r.id === "FRI-470")?.groupKey).toBe("assignee:none");
  });

  it("cycle grouping puts vault rows in a Vault group", () => {
    const rows = merge([note()], { groupBy: "cycle" });
    expect(rows[0].groupLabel).toBe("Vault");
  });

  describe("folding", () => {
    const ctx = (over: Partial<FoldContext>): FoldContext => ({
      collapsed: new Set(),
      peeked: new Map(),
      hidden: new Set(),
      showCompleted: true,
      ...over,
    });
    const shipped = () =>
      merge([note({ id: "FRI-600", linearStatus: "Shipped", linearStatusType: "completed" })])[0];

    it("show-completed off folds closed vault groups, on leaves them open", () => {
      const row = shipped();
      expect(isGroupFolded(row.groupKey, row, ctx({ showCompleted: false }))).toBe(true);
      expect(isGroupFolded(row.groupKey, row, ctx({ showCompleted: true }))).toBe(false);
    });

    it("a hidden state folds the vault group of the same normalized name", () => {
      const row = merge([note({ linearStatus: "Backlog" })])[0];
      expect(isGroupFolded(row.groupKey, row, ctx({ hidden: new Set(["backlog"]) }))).toBe(true);
    });

    it("vault-only states reach the state popover options", () => {
      const row = shipped();
      const options = stateFilterOptions([mirror(), row]);
      expect(options.map((o) => o.name)).toContain("Shipped");
    });
  });
});

describe("Linear verbs ignore a vault row", () => {
  it("a vault row exposes no data-issue-id, so no id resolves to a verb", () => {
    expect(
      resolveLinearTabVerb({
        code: "KeyT",
        mods: { ctrl: false, alt: false, meta: false, shift: false },
        inField: false,
        inLinearZone: true,
        inPanelZone: true,
        detailIssueId: null,
        selectedRowId: null,
      }),
    ).toBeNull();
  });
});
