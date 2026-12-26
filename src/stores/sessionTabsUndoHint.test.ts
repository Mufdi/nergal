import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { configAtom } from "./config";
import { appStore } from "./jotaiStore";
import { softCloseSessionAction } from "./sessionTabs";
import { sessionTabIdsAtom } from "./workspace";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

describe("session closed toast", () => {
  it.each([
    { name: "a rebound leader", overrides: { leader: "ctrl+.", "reopen-tab": "leader y" }, label: "Undo (Ctrl+. Y)" },
    { name: "a chord on the default leader", overrides: { "reopen-tab": "leader y" }, label: "Undo (Ctrl+Space Y)" },
  ])("names the effective binding with $name", ({ overrides, label }) => {
    resetFakeToast();
    appStore.set(configAtom, (prev) => ({ ...prev, keymap_overrides: overrides as Record<string, string> }));
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);

    appStore.set(softCloseSessionAction, "s2");

    expect(JSON.stringify(fakeToast.raised)).toContain(label);
  });
});
