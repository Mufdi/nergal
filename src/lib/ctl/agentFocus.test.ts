import { beforeEach, describe, expect, it, vi } from "vitest";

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
import { commandPaletteOpenAtom, paletteArmedAtom, togglePalette } from "@/stores/shortcuts";
import { handBackToTerminal } from "@/components/worktree/gateFocus";

describe("an agent cannot hand the user's next keystroke to a surface", () => {
  beforeEach(() => {
    appStore.set(commandPaletteOpenAtom, false);
    appStore.set(paletteArmedAtom, true);
  });

  it("palette.set open=true opens the palette unarmed", async () => {
    await ctlHandlers["palette.set"]({ open: true });

    expect(appStore.get(commandPaletteOpenAtom)).toBe(true);
    expect(appStore.get(paletteArmedAtom)).toBe(false);
  });

  it("palette.set open=false leaves the next open armed", async () => {
    await ctlHandlers["palette.set"]({ open: true });
    await ctlHandlers["palette.set"]({ open: false });

    expect(appStore.get(paletteArmedAtom)).toBe(true);
  });

  it("the palette shortcut arms an unarmed palette instead of closing it", async () => {
    await ctlHandlers["palette.set"]({ open: true });

    togglePalette(appStore);

    expect(appStore.get(commandPaletteOpenAtom)).toBe(true);
    expect(appStore.get(paletteArmedAtom)).toBe(true);
  });

  it("the palette shortcut closes an armed palette and opens a closed one armed", () => {
    togglePalette(appStore);
    expect(appStore.get(commandPaletteOpenAtom)).toBe(true);
    expect(appStore.get(paletteArmedAtom)).toBe(true);

    togglePalette(appStore);
    expect(appStore.get(commandPaletteOpenAtom)).toBe(false);
  });
});

describe("the worktree gate does not take or return focus on its own", () => {
  it("hands focus back to the terminal only when the gate held it as the queue emptied", () => {
    expect(handBackToTerminal({ previous: 1, count: 0, gateFocused: true })).toBe(true);
    expect(handBackToTerminal({ previous: 1, count: 0, gateFocused: false })).toBe(false);
    expect(handBackToTerminal({ previous: 2, count: 1, gateFocused: true })).toBe(false);
  });
});
