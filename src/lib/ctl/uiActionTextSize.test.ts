import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { runUiAction } from "@/lib/ctl/uiAction";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";

beforeEach(() => {
  appStore.set(configLoadedAtom, true);
});

describe("ui.action on the text size", () => {
  it("reports no effect when nothing changes", () => {
    expect(runUiAction({ id: "text-size-increase", zone: "sidebar" })).toMatchObject({ effect: false });
    expect(appStore.get(configAtom).terminal_font_size).toBe(13);

    expect(runUiAction({ id: "text-size-reset", zone: "terminal" })).toMatchObject({ effect: false });
    expect(runUiAction({ id: "text-size-increase", zone: "terminal" })).toMatchObject({ effect: true });
  });
});
