import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { commandPaletteOpenAtom } from "@/stores/shortcuts";
import { quakeOpenMapAtom, quakeShellsAtom } from "@/stores/quake";
import { activeSessionIdAtom } from "@/stores/workspace";

const PALETTE_NOTE = "Keyboard focus did not move; the user takes it with a click or the palette shortcut.";
const QUAKE_NOTE = "Keyboard focus did not move; the user takes it with a click or the quake shortcut.";

const call = async (command: "palette.set" | "quake.set", open: boolean) =>
  (await ctlHandlers[command]({ open })) as Record<string, unknown>;

describe("focus note of palette.set and quake.set", () => {
  beforeEach(() => {
    appStore.set(activeSessionIdAtom, "A");
    appStore.set(commandPaletteOpenAtom, false);
    appStore.set(quakeOpenMapAtom, {});
    appStore.set(quakeShellsAtom, { A: [{ shellId: "s1", label: "shell 1", command: null, cwd: null }] });
  });

  it("Opening the palette", async () => {
    expect(await call("palette.set", true)).toEqual({ open: true, note: PALETTE_NOTE });
  });

  it("Opening the quake terminal", async () => {
    expect(await call("quake.set", true)).toEqual({ open: true, shells: ["s1"], note: QUAKE_NOTE });
  });

  // Guard: catches a note on a surface that was already open, or on a close.
  it("No note when nothing opens", async () => {
    appStore.set(commandPaletteOpenAtom, true);
    appStore.set(quakeOpenMapAtom, { A: true });

    for (const open of [true, false, false]) {
      expect(await call("palette.set", open)).toEqual({ open });
      expect(await call("quake.set", open)).toEqual({ open, shells: ["s1"] });
    }
  });
});
