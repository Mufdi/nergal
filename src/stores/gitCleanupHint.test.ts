import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => []),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: vi.fn() }));

import { configAtom } from "./config";
import { transitionAfterCleanupAction } from "./git";
import { appStore } from "./jotaiStore";
import "./shortcuts";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

describe("empty workspace toast after a cleanup", () => {
  it.each([
    { name: "the default binding", overrides: {}, hint: "Ctrl+Space N" },
    { name: "an override", overrides: { "new-session": "ctrl+alt+n" }, hint: "Ctrl+Alt+N" },
  ])("names $name", async ({ overrides, hint }) => {
    resetFakeToast();
    appStore.set(configAtom, (prev) => ({ ...prev, keymap_overrides: overrides as Record<string, string> }));

    await appStore.set(transitionAfterCleanupAction, { deletedSessionId: "gh-s1", workspaceId: "gh-w", warnings: [] });

    expect(fakeToast.raised.map((toast) => (toast as { description?: string }).description)).toContain(
      `Workspace empty. Press ${hint} to start a new session.`,
    );
  });
});
