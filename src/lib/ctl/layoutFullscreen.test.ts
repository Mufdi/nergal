import { beforeEach, describe, expect, it, vi } from "vitest";

const { setFullscreen } = vi.hoisted(() => ({ setFullscreen: vi.fn(() => Promise.resolve()) }));

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setFullscreen }) }));
vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-1"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { terminalFullscreenAtom } from "@/stores/layout";
import { shortcutRegistryAtom } from "@/stores/shortcuts";

describe("fullscreen has one control", () => {
  beforeEach(() => {
    vi.stubGlobal("document", { querySelector: () => null, activeElement: null });
    setFullscreen.mockClear();
    appStore.set(terminalFullscreenAtom, false);
  });

  it("layout.set fullscreen also drives the system window", async () => {
    await ctlHandlers["layout.set"]({ fullscreen: true });

    expect(appStore.get(terminalFullscreenAtom)).toBe(true);
    expect(setFullscreen).toHaveBeenCalledWith(true);
  });

  it("layout.set fullscreen=false after the shortcut leaves the window and the atom in agreement", async () => {
    const shortcut = appStore.get(shortcutRegistryAtom).find((a) => a.id === "fullscreen-terminal");
    shortcut?.handler();
    expect(setFullscreen).toHaveBeenLastCalledWith(true);

    await ctlHandlers["layout.set"]({ fullscreen: false });

    expect(appStore.get(terminalFullscreenAtom)).toBe(false);
    expect(setFullscreen).toHaveBeenLastCalledWith(false);
  });
});
