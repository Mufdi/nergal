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

import reasons from "@/lib/ctl/frontend-reasons.json";
import { keymapHandlers } from "@/lib/ctl/keymapHandlers";
import { appStore } from "@/stores/jotaiStore";
import { configAtom, configBaselineAtom } from "@/stores/config";

const handler = (name: string) => keymapHandlers[name];

function withOverrides(overrides: Record<string, string>) {
  appStore.set(configAtom, { ...appStore.get(configAtom), keymap_overrides: overrides });
  appStore.set(configBaselineAtom, { ...appStore.get(configBaselineAtom), keymap_overrides: overrides });
}

const savedConfigs = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "save_config").map(([, args]) => args);

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  withOverrides({});
});

describe("keymap.set", () => {
  it("Valid override saves", async () => {
    withOverrides({ "open-plan": "ctrl+alt+p" });

    await handler("keymap.set")({ action: "open-files", keys: "ctrl+alt+y" });

    expect(savedConfigs()).toEqual([
      { config: { keymap_overrides: { "open-plan": "ctrl+alt+p", "open-files": "ctrl+alt+y" } } },
    ]);
  });

  it("Collision names the other action", async () => {
    await expect(handler("keymap.set")({ action: "open-files", keys: "leader g" })).rejects.toMatchObject({
      name: "keymap_collision",
      message: expect.stringContaining("focus-worktree-gate"),
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("Bare global key is invalid", async () => {
    await expect(handler("keymap.set")({ action: "open-git", keys: "g" })).rejects.toMatchObject({
      name: "keymap_invalid",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("Reserved combo", async () => {
    await expect(handler("keymap.set")({ action: "open-git", keys: "ctrl+alt+t" })).rejects.toMatchObject({
      name: "keymap_reserved",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("Locked action", async () => {
    await expect(handler("keymap.set")({ action: "session-3", keys: "ctrl+alt+y" })).rejects.toMatchObject({
      name: "keymap_locked",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("Unknown action", async () => {
    await expect(handler("keymap.set")({ action: "no-such-action", keys: "ctrl+alt+y" })).rejects.toMatchObject({
      name: "unknown_shortcut",
    });
    expect(savedConfigs()).toEqual([]);
  });

  it("A non-canonical binding is stored canonically", async () => {
    await handler("keymap.set")({ action: "open-files", keys: "alt+ctrl+y" });

    expect(savedConfigs()).toEqual([{ config: { keymap_overrides: { "open-files": "ctrl+alt+y" } } }]);
  });

  it("Setting the default removes the override", async () => {
    withOverrides({ "open-git": "ctrl+alt+y", "open-plan": "ctrl+alt+p" });

    await handler("keymap.set")({ action: "open-git", keys: "ctrl+shift+g" });

    expect(savedConfigs()).toEqual([{ config: { keymap_overrides: { "open-plan": "ctrl+alt+p" } } }]);
  });

  it("A non-canonical default still removes the override", async () => {
    withOverrides({ "open-git": "ctrl+alt+y" });

    await handler("keymap.set")({ action: "open-git", keys: "shift+ctrl+g" });

    expect(savedConfigs()).toEqual([{ config: { keymap_overrides: {} } }]);
  });

  it("saves only keymap_overrides", async () => {
    await handler("keymap.set")({ action: "open-files", keys: "ctrl+alt+y" });

    const [{ config }] = savedConfigs();
    expect(Object.keys(config)).toEqual(["keymap_overrides"]);
  });
});

describe("keymap.reset", () => {
  it("Reset one", async () => {
    withOverrides({ "open-git": "ctrl+alt+y", "open-plan": "ctrl+alt+p" });

    await handler("keymap.reset")({ action: "open-git" });

    expect(savedConfigs()).toEqual([{ config: { keymap_overrides: { "open-plan": "ctrl+alt+p" } } }]);
  });

  it("refuses an unknown action", async () => {
    await expect(handler("keymap.reset")({ action: "no-such-action" })).rejects.toMatchObject({
      name: "unknown_shortcut",
    });
  });

  it("keymap.reset-all saves an empty map", async () => {
    withOverrides({ "open-git": "ctrl+alt+y" });

    await handler("keymap.reset-all")({});

    expect(savedConfigs()).toEqual([{ config: { keymap_overrides: {} } }]);
  });
});

describe("keymap.list", () => {
  it("rows carry locked and overridden", async () => {
    withOverrides({ "open-git": "ctrl+alt+y" });

    const result = (await handler("keymap.list")({})) as {
      shortcuts: { id: string; keys: string; locked: boolean; overridden: boolean }[];
    };
    const row = (id: string) => result.shortcuts.find((r) => r.id === id);

    expect(row("open-git")).toMatchObject({ keys: "ctrl+alt+y", locked: false, overridden: true });
    expect(row("session-3")).toMatchObject({ locked: true, overridden: false });
    expect(row("open-plan")).toMatchObject({ locked: false, overridden: false });
  });
});

describe("keymap refusal reasons", () => {
  it("lists every keymap reason in frontend-reasons.json", () => {
    for (const reason of ["keymap_collision", "keymap_reserved", "keymap_locked", "keymap_invalid", "unknown_shortcut"]) {
      expect(reasons, reason).toContain(reason);
    }
  });
});
