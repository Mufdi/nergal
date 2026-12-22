import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import { scratchpadHandlers } from "@/lib/ctl/scratchpadHandlers";
import { registerMountedEditor } from "@/components/scratchpad/mountedEditors";
import { scratchpadDirtyAtom } from "@/stores/scratchpad";
import { appStore } from "@/stores/jotaiStore";

const editors = () => scratchpadHandlers["scratchpad.editors"]({}) as { mounted: string[]; dirty: string[] };

beforeEach(() => {
  appStore.set(scratchpadDirtyAtom, {});
});

describe("scratchpad.editors", () => {
  it("lists exactly the tabs that have a mounted editor", () => {
    const offA = registerMountedEditor("t1");
    const offB = registerMountedEditor("t2");

    expect([...editors().mounted].sort()).toEqual(["t1", "t2"]);

    offA();
    expect(editors().mounted).toEqual(["t2"]);

    offB();
    expect(editors().mounted).toEqual([]);
  });

  it("A dirty tab is refused: reports the tabs with unsaved edits", () => {
    appStore.set(scratchpadDirtyAtom, { t1: true, t2: false, t3: true });

    expect([...editors().dirty].sort()).toEqual(["t1", "t3"]);
  });

  it("keeps a tab mounted until every registration of it is released", () => {
    const first = registerMountedEditor("t1");
    const second = registerMountedEditor("t1");

    first();
    expect(editors().mounted).toEqual(["t1"]);

    second();
    expect(editors().mounted).toEqual([]);
  });
});
