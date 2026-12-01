import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn() }));

import { activeSessionIdAtom, workspacesAtom } from "./workspace";
import {
  consumeLinearDetailCloseFocusSuppress,
  consumeVaultDetailCloseFocusSuppress,
  linearDetailIssueIdAtom,
  linearVaultDetailAtom,
  linearVaultErrorAtom,
  linearVaultIssuesAtom,
  openLinearVaultDetailAtom,
  refreshLinearVault,
  type VaultIssueView,
} from "./linear";
import {
  isNestedPopupTarget,
  resolveVaultDetailKey,
  vaultDetailOnClose,
  vaultDetailOwnsSave,
} from "./linearVaultDetailKeys";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };
const base = {
  code: "KeyM",
  mods: NO_MODS,
  targetInCard: true,
  targetInField: false,
  targetInNestedPopup: false,
  mode: "view" as const,
  editable: true,
  saving: false,
};

const LINEAR_ID = "2cec522a-f486-4f16-83ac-88697a064270";
const target = { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" };

const note: VaultIssueView = {
  id: "FRI-469",
  title: "Skills browser integrado",
  projectDir: "Nergal",
  labels: [],
  hash: "h1",
};

function storeWithActiveWorkspace(id: string) {
  const store = createStore();
  store.set(workspacesAtom, [{ id, sessions: [{ id: `s-${id}`, workspace_id: id }] }] as never);
  store.set(activeSessionIdAtom, `s-${id}`);
  return store;
}

function drainSuppressFlags() {
  consumeLinearDetailCloseFocusSuppress();
  consumeVaultDetailCloseFocusSuppress();
}

describe("Ctrl/Cmd+S outside the editor in edit mode", () => {
  const save = {
    ...base,
    code: "KeyS",
    mode: "edit" as const,
    targetInField: false,
    mods: { ...NO_MODS, ctrl: true },
  };

  it("resolves to save when focus is in the card but outside the editor", () => {
    expect(resolveVaultDetailKey(save)).toBe("save");
    expect(resolveVaultDetailKey({ ...save, mods: { ...NO_MODS, meta: true } })).toBe("save");
  });

  it("still ignores the key while a save is in flight", () => {
    expect(resolveVaultDetailKey({ ...save, saving: true })).toBe("none");
  });

  it("the detail owns the save shortcut only in edit mode with the card open", () => {
    expect(vaultDetailOwnsSave({ vaultDetailOpen: true, mode: "edit" })).toBe(true);
    expect(vaultDetailOwnsSave({ vaultDetailOpen: true, mode: "view" })).toBe(false);
    expect(vaultDetailOwnsSave({ vaultDetailOpen: false, mode: "edit" })).toBe(false);
  });
});

describe("Esc from a nested popup inside the card", () => {
  const esc = { ...base, code: "Escape" };

  it("is left to the popup in edit and view mode", () => {
    expect(resolveVaultDetailKey({ ...esc, mode: "edit", targetInNestedPopup: true })).toBe("none");
    expect(resolveVaultDetailKey({ ...esc, mode: "view", targetInNestedPopup: true })).toBe("none");
  });

  it("still leaves edit mode or closes when no popup holds the target", () => {
    expect(resolveVaultDetailKey({ ...esc, mode: "edit" })).toBe("leave-edit");
    expect(resolveVaultDetailKey({ ...esc, mode: "view" })).toBe("close");
  });

  it("vaultDetailOnClose is the only path the capture listener has, and it never closes in edit", () => {
    expect(vaultDetailOnClose("edit")).toBe("leave-edit");
  });

  describe("isNestedPopupTarget", () => {
    const withMatch = (selectors: string[]) => ({
      closest: (sel: string) => (selectors.some((s) => sel.includes(s)) ? {} : null),
    });

    it("recognises the CodeMirror panels container", () => {
      expect(isNestedPopupTarget(withMatch([".cm-panels"]))).toBe(true);
    });

    it("recognises a floating popup", () => {
      expect(isNestedPopupTarget(withMatch(["[data-floating-popup]"]))).toBe(true);
    });

    it("is false for any other element or a missing target", () => {
      expect(isNestedPopupTarget(withMatch([]))).toBe(false);
      expect(isNestedPopupTarget(null)).toBe(false);
    });
  });
});

describe("switching between the two details keeps focus on the new card", () => {
  beforeEach(drainSuppressFlags);

  it("opening the vault detail over a Linear detail arms the Linear close-focus suppression", () => {
    const store = createStore();
    store.set(linearDetailIssueIdAtom, LINEAR_ID);
    store.set(openLinearVaultDetailAtom, target);
    expect(consumeLinearDetailCloseFocusSuppress()).toBe(true);
    expect(consumeLinearDetailCloseFocusSuppress()).toBe(false);
  });

  it("opening the vault detail with no Linear detail open arms nothing", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, target);
    expect(consumeLinearDetailCloseFocusSuppress()).toBe(false);
  });

  it("opening a Linear detail over the vault detail arms the vault close-focus suppression", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, target);
    drainSuppressFlags();
    store.set(linearDetailIssueIdAtom, LINEAR_ID);
    expect(consumeVaultDetailCloseFocusSuppress()).toBe(true);
    expect(consumeVaultDetailCloseFocusSuppress()).toBe(false);
  });

  it("closing the Linear detail with no vault detail open arms nothing", () => {
    const store = createStore();
    store.set(linearDetailIssueIdAtom, LINEAR_ID);
    store.set(linearDetailIssueIdAtom, null);
    expect(consumeVaultDetailCloseFocusSuppress()).toBe(false);
  });
});

describe("re-opening the same vault issue", () => {
  it("keeps the same target object so an unsaved draft is not reset", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, target);
    const first = store.get(linearVaultDetailAtom);
    store.set(openLinearVaultDetailAtom, { ...target });
    expect(store.get(linearVaultDetailAtom)).toBe(first);
  });

  it("a different issue replaces the target", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, target);
    store.set(openLinearVaultDetailAtom, { ...target, id: "FRI-470" });
    expect(store.get(linearVaultDetailAtom)?.id).toBe("FRI-470");
  });

  it("the same id in another workspace or project is a different target", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, target);
    store.set(openLinearVaultDetailAtom, { ...target, workspaceId: "w2" });
    expect(store.get(linearVaultDetailAtom)?.workspaceId).toBe("w2");
    store.set(openLinearVaultDetailAtom, { ...target, workspaceId: "w2", projectDir: "Other" });
    expect(store.get(linearVaultDetailAtom)?.projectDir).toBe("Other");
  });
});

describe("vault listing failures and workspace switches", () => {
  beforeEach(() => {
    invoke.mockReset();
    vi.spyOn(console, "warn").mockImplementation(() => {});
  });

  it("clears the previous workspace's rows before the new response", async () => {
    let resolve!: (v: unknown) => void;
    invoke.mockReturnValue(new Promise((r) => (resolve = r)));
    const store = storeWithActiveWorkspace("w2");
    store.set(linearVaultIssuesAtom, [note]);
    const pending = refreshLinearVault(store, "w2");
    expect(store.get(linearVaultIssuesAtom)).toEqual([]);
    resolve({ vaultConfigured: true, workspaceId: "w2", issues: [] });
    await pending;
  });

  it("a failed listing for a new workspace leaves the list empty", async () => {
    invoke.mockRejectedValue(new Error("boom"));
    const store = storeWithActiveWorkspace("w2");
    store.set(linearVaultIssuesAtom, [note]);
    await refreshLinearVault(store, "w2");
    expect(store.get(linearVaultIssuesAtom)).toEqual([]);
  });

  it("a failed listing sets a visible error and the next success clears it", async () => {
    const store = storeWithActiveWorkspace("w1");
    expect(store.get(linearVaultErrorAtom)).toBeNull();
    invoke.mockRejectedValueOnce(new Error("boom"));
    await refreshLinearVault(store, "w1");
    expect(store.get(linearVaultErrorAtom)).toBe("Could not read the vault issues.");
    invoke.mockResolvedValueOnce({ vaultConfigured: true, workspaceId: "w1", issues: [note] });
    await refreshLinearVault(store, "w1");
    expect(store.get(linearVaultErrorAtom)).toBeNull();
    expect(store.get(linearVaultIssuesAtom)).toEqual([note]);
  });
});
