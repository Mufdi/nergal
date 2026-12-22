import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => ({}) as Record<string, (event: { payload: unknown }) => Promise<void> | void>);

vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, cb: (event: { payload: unknown }) => void) => {
    listeners[name] = cb;
    return Promise.resolve(() => {});
  },
}));

import { appStore } from "@/stores/jotaiStore";
import {
  bootstrapScratchpad,
  loadTabContentIfNeeded,
  scratchpadContentAtom,
  scratchpadDirtyAtom,
  scratchpadOpenAtom,
} from "@/stores/scratchpad";

let disk: Record<string, string>;

beforeEach(async () => {
  disk = { t1: "a" };
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string, args?: { tabId?: string }) => {
    if (cmd === "scratchpad_read_tab") return disk[args?.tabId ?? ""] ?? "";
    if (cmd === "scratchpad_list_tabs") return [{ tab_id: "t1", position: 0, last_modified_ms: 1 }];
    if (cmd === "scratchpad_get_path") return "/scratch";
    if (cmd === "scratchpad_get_geometry") return null;
    return undefined;
  });
  appStore.set(scratchpadContentAtom, {});
  appStore.set(scratchpadDirtyAtom, {});
  appStore.set(scratchpadOpenAtom, false);
  await bootstrapScratchpad();
});

describe("A write to a cached closed tab shows after reopening", () => {
  it("refreshes the clean cached buffer so a reopened editor mounts the new text", async () => {
    await loadTabContentIfNeeded("t1");
    expect(appStore.get(scratchpadContentAtom).t1).toBe("a");

    disk.t1 = "b";
    await listeners["scratchpad:tab-changed"]({ payload: { tab_id: "t1", hash_hex: "h" } });

    invokeMock.mockClear();
    await loadTabContentIfNeeded("t1");

    expect(appStore.get(scratchpadContentAtom).t1).toBe("b");
    expect(invokeMock.mock.calls.filter(([cmd]) => cmd === "scratchpad_write_tab")).toEqual([]);
  });
});
