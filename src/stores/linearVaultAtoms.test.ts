import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn() }));

import { configAtom } from "./config";
import { activeSessionIdAtom, workspacesAtom } from "./workspace";
import {
  linearDetailIssueIdAtom,
  linearShowVaultAtom,
  linearVaultConfiguredAtom,
  linearVaultDetailAtom,
  linearVaultIssuesAtom,
  openLinearVaultDetailAtom,
  refreshLinearVault,
  type VaultIssueView,
} from "./linear";

const note: VaultIssueView = {
  id: "FRI-469",
  title: "Skills browser integrado",
  projectDir: "Nergal",
  labels: ["Feature"],
  hash: "h1",
};

function storeWithActiveWorkspace(id: string) {
  const store = createStore();
  store.set(workspacesAtom, [
    { id, sessions: [{ id: `s-${id}`, workspace_id: id }] },
  ] as never);
  store.set(activeSessionIdAtom, `s-${id}`);
  return store;
}

describe("linear vault switch and listing atoms", () => {
  beforeEach(() => invoke.mockReset());

  it("the switch is off by default", () => {
    expect(createStore().get(linearShowVaultAtom)).toBe(false);
  });

  it("turning the switch on persists only linear_show_vault", () => {
    invoke.mockResolvedValue(undefined);
    const store = createStore();
    store.set(linearShowVaultAtom, true);
    expect(invoke).toHaveBeenCalledWith("save_config", { config: { linear_show_vault: true } });
    expect(store.get(configAtom).linear_show_vault).toBe(true);
    expect(store.get(linearShowVaultAtom)).toBe(true);
  });

  it("refreshLinearVault lists the active workspace's notes", async () => {
    invoke.mockResolvedValue({ vaultConfigured: true, workspaceId: "w1", issues: [note] });
    const store = storeWithActiveWorkspace("w1");
    await refreshLinearVault(store, "w1");
    expect(invoke).toHaveBeenCalledWith("linear_vault_list_issues", { workspaceId: "w1" });
    expect(store.get(linearVaultIssuesAtom)).toEqual([note]);
    expect(store.get(linearVaultConfiguredAtom)).toBe(true);
  });

  it("a workspace without a vault clears the list and flags the notice", async () => {
    invoke.mockResolvedValue({ vaultConfigured: false, workspaceId: "w1", issues: [] });
    const store = storeWithActiveWorkspace("w1");
    store.set(linearVaultIssuesAtom, [note]);
    await refreshLinearVault(store, "w1");
    expect(store.get(linearVaultIssuesAtom)).toEqual([]);
    expect(store.get(linearVaultConfiguredAtom)).toBe(false);
  });

  it("drops a response whose workspace is no longer the active one", async () => {
    let resolve!: (v: unknown) => void;
    invoke.mockReturnValue(new Promise((r) => (resolve = r)));
    const store = storeWithActiveWorkspace("w1");
    const pending = refreshLinearVault(store, "w1");
    store.set(workspacesAtom, [
      { id: "w2", sessions: [{ id: "s-w2", workspace_id: "w2" }] },
    ] as never);
    store.set(activeSessionIdAtom, "s-w2");
    resolve({ vaultConfigured: true, workspaceId: "w1", issues: [note] });
    await pending;
    expect(store.get(linearVaultIssuesAtom)).toEqual([]);
  });

  it("opening the vault detail clears the Linear detail", () => {
    const store = createStore();
    store.set(linearDetailIssueIdAtom, "2cec522a-f486-4f16-83ac-88697a064270");
    store.set(openLinearVaultDetailAtom, { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" });
    expect(store.get(linearDetailIssueIdAtom)).toBeNull();
    expect(store.get(linearVaultDetailAtom)).toEqual({
      workspaceId: "w1",
      projectDir: "Nergal",
      id: "FRI-469",
    });
  });
});
