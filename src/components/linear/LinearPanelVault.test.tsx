// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn(), subscribe: vi.fn(() => () => {}) }));

import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { configAtom } from "@/stores/config";
import {
  linearAssignedToMeAtom,
  linearDetailIssueIdAtom,
  linearIssuesAtom,
  linearShowVaultAtom,
  linearSyncStatusAtom,
  linearTeamFilterAtom,
  linearVaultConfiguredAtom,
  linearVaultDetailAtom,
  linearVaultIssuesAtom,
  mergeVaultRows,
  type IssueView,
  type VaultIssueView,
} from "@/stores/linear";
import { LinearPanel } from "./LinearPanel";
import { LinearTaskDetail } from "./LinearTaskDetail";
import { VaultIssueRow } from "./VaultIssueRow";
import { installDomShims } from "./vaultTestSupport";

const vaultNote: VaultIssueView = {
  id: "FRI-469",
  title: "Skills browser integrado",
  projectDir: "Nergal",
  project: "Nergal",
  linearStatus: "Backlog",
  linearStatusType: "backlog",
  labels: ["Feature"],
  hash: "h",
};

const mirrorIssue: IssueView = {
  id: "2cec522a-f486-4f16-83ac-88697a064270",
  identifier: "FRI-637",
  teamId: "t1",
  title: "Live mirror issue",
  priority: 0,
  stateId: "s1",
  stateName: "Todo",
  stateType: "unstarted",
  assigneeId: "viewer-1",
  stale: false,
  labels: [],
};

function mountPanel() {
  return render(
    <Provider store={appStore}>
      <LinearPanel />
    </Provider>,
  );
}

const panelRoot = () =>
  document.querySelector<HTMLElement>("[data-focus-zone='linear'][tabindex]") as HTMLElement;

describe("VaultIssueRow", () => {
  afterEach(() => cleanup());

  it("a vault row shows no Linear controls and no data-issue-id", () => {
    const row = mergeVaultRows({
      mirrorIssues: [],
      mirrorProjects: [],
      vault: [vaultNote],
      groupBy: "state",
      labelFilter: new Set(),
      projectFilter: null,
    })[0];
    render(<VaultIssueRow row={row} selected onOpen={() => {}} />);
    const el = document.querySelector("[data-vault-issue-id='FRI-469']") as HTMLElement;
    expect(el).not.toBeNull();
    expect(el.hasAttribute("data-issue-id")).toBe(false);
    expect(el.querySelector("button")).toBeNull();
    expect(screen.getByText("Skills browser integrado")).toBeTruthy();
    expect(document.querySelector("[data-issue-id]")).toBeNull();
  });

  it("clicking the row opens it", () => {
    const row = mergeVaultRows({
      mirrorIssues: [],
      mirrorProjects: [],
      vault: [vaultNote],
      groupBy: "state",
      labelFilter: new Set(),
      projectFilter: null,
    })[0];
    const onOpen = vi.fn();
    render(<VaultIssueRow row={row} selected={false} onOpen={onOpen} />);
    fireEvent.click(document.querySelector("[data-vault-issue-id='FRI-469']") as HTMLElement);
    expect(onOpen).toHaveBeenCalledTimes(1);
  });
});

describe("LinearPanel with vault issues", () => {
  beforeEach(() => {
    installDomShims();
    invoke.mockReset();
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "linear_read_projects") return Promise.resolve([{ id: "p1", name: "Nergal" }]);
      return Promise.resolve([]);
    });
    appStore.set(configAtom, { ...appStore.get(configAtom), linear_show_vault: true });
    appStore.set(focusZoneAtom, "panel");
    appStore.set(linearSyncStatusAtom, {
      state: "ok",
      viewerId: "viewer-1",
      selectedTeamIds: ["t1"],
      baselineDone: true,
      keyOnDisk: true,
    });
    appStore.set(linearIssuesAtom, [mirrorIssue]);
    appStore.set(linearAssignedToMeAtom, true);
    appStore.set(linearTeamFilterAtom, "t1");
    appStore.set(linearVaultIssuesAtom, [vaultNote]);
    appStore.set(linearVaultConfiguredAtom, true);
    appStore.set(linearVaultDetailAtom, null);
    appStore.set(linearDetailIssueIdAtom, null);
  });
  afterEach(() => cleanup());

  it("a vault row survives the default assigned-to-me and a team filter", () => {
    appStore.set(linearTeamFilterAtom, "t-other");
    mountPanel();
    expect(document.querySelector("[data-vault-issue-id='FRI-469']")).not.toBeNull();
    expect(screen.queryByText("Live mirror issue")).toBeNull();
  });

  it("the vault rows are hidden while the switch is off", () => {
    appStore.set(configAtom, { ...appStore.get(configAtom), linear_show_vault: false });
    mountPanel();
    expect(document.querySelector("[data-vault-issue-id]")).toBeNull();
  });

  it("shows the no-vault notice when the workspace has no vault", () => {
    appStore.set(linearVaultConfiguredAtom, false);
    appStore.set(linearVaultIssuesAtom, []);
    mountPanel();
    expect(screen.getByText("Set an Obsidian vault in Settings to show vault issues.")).toBeTruthy();
  });

  it("V toggles the switch and saves it", () => {
    appStore.set(configAtom, { ...appStore.get(configAtom), linear_show_vault: false });
    mountPanel();
    fireEvent.keyDown(panelRoot(), { key: "v", code: "KeyV" });
    expect(appStore.get(linearShowVaultAtom)).toBe(true);
    expect(invoke).toHaveBeenCalledWith("save_config", { config: { linear_show_vault: true } });
  });

  it("V does nothing while typing in an input or with a modifier", () => {
    mountPanel();
    const input = document.createElement("input");
    panelRoot().appendChild(input);
    input.focus();
    fireEvent.keyDown(input, { key: "v", code: "KeyV" });
    fireEvent.keyDown(panelRoot(), { key: "v", code: "KeyV", ctrlKey: true });
    expect(appStore.get(linearShowVaultAtom)).toBe(true);
  });

  it("Enter on a vault row opens the vault detail", () => {
    mountPanel();
    const row = document.querySelector("[data-vault-issue-id='FRI-469']") as HTMLElement;
    fireEvent.click(row);
    expect(appStore.get(linearVaultDetailAtom)).toMatchObject({ id: "FRI-469", projectDir: "Nergal" });
  });

  it("the panel list keys do not act while the vault detail is open", () => {
    mountPanel();
    appStore.set(linearVaultDetailAtom, { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" });
    fireEvent.keyDown(panelRoot(), { key: "v", code: "KeyV" });
    expect(appStore.get(linearShowVaultAtom)).toBe(true);
    expect(invoke).not.toHaveBeenCalledWith("save_config", expect.anything());
  });
});

describe("Linear verbs on a vault row", () => {
  beforeEach(() => {
    installDomShims();
    invoke.mockReset();
    invoke.mockResolvedValue(null);
    appStore.set(linearVaultDetailAtom, null);
    appStore.set(linearDetailIssueIdAtom, null);
  });
  afterEach(() => cleanup());

  it.each(["KeyP", "KeyB", "KeyS", "KeyW", "KeyT"])(
    "%s with a vault row selected runs no pin, bind, send, worktree or tab action",
    async (code) => {
      render(
        <Provider store={appStore}>
          <LinearTaskDetail />
          <div data-focus-zone="linear" tabIndex={-1}>
            <div data-nav-item data-nav-selected="true" data-vault-issue-id="FRI-469" />
          </div>
        </Provider>,
      );
      const before = invoke.mock.calls.length;
      const target = document.querySelector("[data-vault-issue-id]") as HTMLElement;
      await act(async () => {
        fireEvent.keyDown(target, { key: code.slice(3).toLowerCase(), code });
      });
      expect(invoke.mock.calls.length).toBe(before);
    },
  );

  it("the Linear verb listener returns early while the vault detail is open", async () => {
    render(
      <Provider store={appStore}>
        <LinearTaskDetail />
        <div data-focus-zone="linear" tabIndex={-1}>
          <div data-nav-item data-nav-selected="true" data-issue-id="uuid-1" />
        </div>
      </Provider>,
    );
    appStore.set(linearVaultDetailAtom, { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" });
    const before = invoke.mock.calls.length;
    const target = document.querySelector("[data-issue-id]") as HTMLElement;
    await act(async () => {
      fireEvent.keyDown(target, { key: "p", code: "KeyP" });
      fireEvent.keyDown(target, { key: "t", code: "KeyT" });
    });
    expect(invoke.mock.calls.length).toBe(before);
  });
});
