import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));
vi.mock("@/components/terminal/terminalService", () => ({ hasTerminal: () => false }));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import keymapSectionSrc from "@/components/settings/KeymapSection.tsx?raw";
import { LOCKED_SHORTCUT_IDS, validateCombo } from "@/lib/keymap";
import { keymapHandlers } from "@/lib/ctl/keymapHandlers";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { resolvedShortcutsAtom } from "@/stores/shortcuts";

const effective = () => appStore.get(resolvedShortcutsAtom).map((a) => ({ id: a.id, keys: a.keys }));

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: {} });
});

describe("keymap editor and keymap.set share one validator", () => {
  it("Editor and command agree on a collision", async () => {
    const editor = validateCombo("leader g", "open-files", effective());

    expect(editor.ok).toBe(false);
    expect(editor.reason).toContain("focus-worktree-gate");
    await expect(keymapHandlers["keymap.set"]({ action: "open-files", keys: "leader g" })).rejects.toMatchObject({
      name: "keymap_collision",
      message: expect.stringContaining("focus-worktree-gate"),
    });
  });

  it("Editor and command agree on a bare global key", async () => {
    const editor = validateCombo("g", "open-git", effective());

    expect(editor).toMatchObject({ ok: false, kind: "invalid" });
    await expect(keymapHandlers["keymap.set"]({ action: "open-git", keys: "g" })).rejects.toMatchObject({
      name: "keymap_invalid",
    });
  });

  it("Locked shortcut", async () => {
    expect(LOCKED_SHORTCUT_IDS.has("session-3")).toBe(true);
    expect(keymapSectionSrc).toMatch(/const locked = LOCKED_SHORTCUT_IDS\.has\(action\.id\)/);
    await expect(keymapHandlers["keymap.set"]({ action: "session-3", keys: "ctrl+alt+y" })).rejects.toMatchObject({
      name: "keymap_locked",
    });
  });

  it("A binding equal to the default removes the override", async () => {
    appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: { "open-git": "ctrl+alt+y" } });

    await keymapHandlers["keymap.set"]({ action: "open-git", keys: "ctrl+shift+g" });

    expect(invokeMock).toHaveBeenCalledWith("save_config", { config: { keymap_overrides: {} } });
    expect(keymapSectionSrc).toMatch(/def\.keys === keys\) delete next\[/);
  });

  it("the editor validates through validateCombo", () => {
    expect(keymapSectionSrc).toMatch(/validateCombo\(keys, capturingId!, effectiveList\)/);
  });
});
