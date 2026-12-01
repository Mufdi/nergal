import { describe, expect, it, vi } from "vitest";
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: vi.fn() }));

import { createStore } from "jotai";
import {
  resolveVaultDetailKey,
  vaultDetailAfterLinearDetail,
  vaultDetailOnClose,
  vaultSaveErrorMessage,
} from "./linearVaultDetailKeys";
import { linearVaultDetailAtom, openLinearVaultDetailAtom } from "./linear";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };
const base = {
  code: "KeyM",
  mods: NO_MODS,
  targetInCard: true,
  targetInField: false,
  mode: "view" as const,
  editable: true,
  saving: false,
};

describe("resolveVaultDetailKey", () => {
  it("M enters edit mode for an editable note", () => {
    expect(resolveVaultDetailKey(base)).toBe("enter-edit");
  });

  it("M does nothing for a note that is not editable", () => {
    expect(resolveVaultDetailKey({ ...base, editable: false })).toBe("none");
  });

  it("M does nothing inside a field or editor, or outside the card", () => {
    expect(resolveVaultDetailKey({ ...base, targetInField: true })).toBe("none");
    expect(resolveVaultDetailKey({ ...base, targetInCard: false })).toBe("none");
  });

  it("M with a modifier does nothing", () => {
    expect(resolveVaultDetailKey({ ...base, mods: { ...NO_MODS, ctrl: true } })).toBe("none");
  });

  it.each(["KeyS", "KeyP", "KeyB", "KeyW"])("%s does nothing", (code) => {
    expect(resolveVaultDetailKey({ ...base, code })).toBe("none");
  });

  it("Esc in edit mode leaves edit mode from the editor or from the card header", () => {
    const esc = { ...base, code: "Escape", mode: "edit" as const };
    expect(resolveVaultDetailKey({ ...esc, targetInField: true })).toBe("leave-edit");
    expect(resolveVaultDetailKey({ ...esc, targetInField: false })).toBe("leave-edit");
  });

  it("Esc in view mode closes the detail", () => {
    expect(resolveVaultDetailKey({ ...base, code: "Escape" })).toBe("close");
  });

  it("Esc and M with focus outside the card are not taken", () => {
    expect(
      resolveVaultDetailKey({ ...base, code: "Escape", mode: "edit", targetInCard: false }),
    ).toBe("none");
    expect(resolveVaultDetailKey({ ...base, targetInCard: false })).toBe("none");
  });

  describe("Mod-s", () => {
    const save = { ...base, code: "KeyS", mode: "edit" as const, targetInField: true };

    it("saves with Ctrl or Meta in edit mode", () => {
      expect(resolveVaultDetailKey({ ...save, mods: { ...NO_MODS, ctrl: true } })).toBe("save");
      expect(resolveVaultDetailKey({ ...save, mods: { ...NO_MODS, meta: true } })).toBe("save");
    });

    it("does nothing while a save is in flight", () => {
      expect(
        resolveVaultDetailKey({ ...save, mods: { ...NO_MODS, ctrl: true }, saving: true }),
      ).toBe("none");
    });

    it("does nothing in view mode", () => {
      expect(
        resolveVaultDetailKey({ ...save, mode: "view", mods: { ...NO_MODS, ctrl: true } }),
      ).toBe("none");
    });
  });
});

describe("T and O in the vault detail", () => {
  const t = { ...base, code: "KeyT" };
  const o = { ...base, code: "KeyO" };

  it("T opens the issue as a tab from the card", () => {
    expect(resolveVaultDetailKey(t)).toBe("open-tab");
  });

  it("T does nothing inside the vault tab", () => {
    expect(resolveVaultDetailKey({ ...t, inTab: true })).toBe("none");
  });

  it("O opens the note in Obsidian from the card and from the tab", () => {
    expect(resolveVaultDetailKey(o)).toBe("open-in-obsidian");
    expect(resolveVaultDetailKey({ ...o, inTab: true })).toBe("open-in-obsidian");
  });

  it.each([t, o])("%j does nothing while editing", (input) => {
    expect(resolveVaultDetailKey({ ...input, mode: "edit" })).toBe("none");
  });

  it.each([t, o])("%j does nothing inside a field", (input) => {
    expect(resolveVaultDetailKey({ ...input, targetInField: true })).toBe("none");
  });

  it.each([t, o])("%j does nothing outside the card", (input) => {
    expect(resolveVaultDetailKey({ ...input, targetInCard: false })).toBe("none");
  });

  it.each(["ctrl", "alt", "meta", "shift"] as const)("%s modifier blocks T and O", (mod) => {
    const mods = { ...NO_MODS, [mod]: true };
    expect(resolveVaultDetailKey({ ...t, mods })).toBe("none");
    expect(resolveVaultDetailKey({ ...o, mods })).toBe("none");
  });
});

describe("vaultDetailOnClose", () => {
  it("leaves edit mode instead of closing the card while editing", () => {
    expect(vaultDetailOnClose("edit")).toBe("leave-edit");
  });

  it("closes the card in view mode", () => {
    expect(vaultDetailOnClose("view")).toBe("close");
  });
});

describe("vaultSaveErrorMessage", () => {
  const CHANGED = "The note changed on disk. Reopen it to edit.";

  it("passes a refusal string through", () => {
    expect(vaultSaveErrorMessage(CHANGED)).toBe(CHANGED);
  });

  it("reads the message of an Error", () => {
    expect(vaultSaveErrorMessage(new Error(CHANGED))).toBe(CHANGED);
  });

  it("falls back to a generic message for an unknown rejection", () => {
    expect(vaultSaveErrorMessage(undefined)).toBe("Could not save the note.");
  });
});

describe("one detail at a time", () => {
  const open = { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" };

  it("a Linear detail id closes the vault detail", () => {
    expect(vaultDetailAfterLinearDetail(open, "2cec522a-f486-4f16-83ac-88697a064270")).toBeNull();
  });

  it("no Linear detail leaves the vault detail as it is", () => {
    expect(vaultDetailAfterLinearDetail(open, null)).toEqual(open);
    expect(vaultDetailAfterLinearDetail(null, null)).toBeNull();
  });

  it("opening the vault detail leaves it set in the store", () => {
    const store = createStore();
    store.set(openLinearVaultDetailAtom, open);
    expect(store.get(linearVaultDetailAtom)).toEqual(open);
  });
});
