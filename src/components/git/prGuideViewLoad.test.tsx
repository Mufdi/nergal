// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { click, guideChunk, open, resetWorld, rightPanel, writeGuide } from "@/test/prGuideWorld";
import { within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const load = vi.hoisted(() => ({ fails: false }));

vi.mock("@/lib/tauri", async () => {
  const fake = await import("@/test/prGuideTauri");
  return {
    ...fake,
    invoke: (cmd: string, args?: Record<string, unknown>) =>
      load.fails && cmd === "get_pr_diff" ? Promise.reject("gh is offline") : fake.invoke(cmd, args),
  };
});
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/components/terminal/terminalService")>()),
  hasTerminal: () => false,
  focusActive: () => {},
  sendSpecialKeyToActive: () => {},
  destroy: () => {},
}));

beforeEach(() => {
  load.fails = false;
  resetWorld();
});

describe("A Diff view that failed to load", () => {
  it("leaves the guide readable, and Open in Diff only changes the view", async () => {
    load.fails = true;
    await open();
    expect(rightPanel().textContent).toContain("gh is offline");
    await writeGuide();

    expect(guideChunk(3)).not.toBeNull();
    await click(within(guideChunk(3) as HTMLElement).getByRole("button", { name: "Open in Diff" }));

    expect(rightPanel().textContent).toContain("gh is offline");
  });
});
