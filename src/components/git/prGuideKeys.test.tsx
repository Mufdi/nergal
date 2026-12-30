// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  button,
  finish,
  listRead,
  open,
  press,
  rightPanel,
  useClock,
  writeGuide,
} from "@/test/prGuideWorld";
import { act, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetNextWorld } from "@/test/prGuideNextWorld";
import { next } from "@/test/prGuideNextTauri";
import { backend } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@tauri-apps/api/core", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@tauri-apps/api/core")>();
  const fake = await import("@/test/prGuideNextTauri");
  return {
    ...actual,
    invoke: (cmd: string, args?: Record<string, unknown>) =>
      cmd === "terminal_clipboard_write" ? fake.invoke(cmd, args) : actual.invoke(cmd, args),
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
  useClock();
  resetNextWorld();
});
afterEach(() => {
  vi.useRealTimers();
});

const HINT = "This guide is for an earlier version.";

async function olderGuide() {
  await open();
  await writeGuide();
  vi.setSystemTime(Date.now() + 1_000);
  await act(async () => listRead("bbb222"));
  expect(rightPanel().textContent).toContain(HINT);
}

describe("Keys of the guide", () => {
  it("U writes the guide again only when it is for an earlier version", async () => {
    await open();
    await writeGuide();
    await press("KeyU");
    expect(backend.runs).toHaveLength(1);

    vi.setSystemTime(Date.now() + 1_000);
    await act(async () => listRead("bbb222"));
    await press("KeyU");
    expect(backend.runs).toHaveLength(2);
    await press("KeyU");
    expect(backend.runs).toHaveLength(2);
    await finish();
  });

  it("U outside the viewer, held, or in the Diff view sends nothing", async () => {
    await olderGuide();
    await press("KeyU", { repeat: true });
    await act(async () => screen.getByLabelText("outside").focus());
    await press("KeyU");
    await act(async () => rightPanel().querySelector<HTMLElement>("[data-scrollable]")!.focus());
    await press("KeyG");
    await press("KeyU");
    expect(backend.runs).toHaveLength(1);
  });

  it("The button keeps its name with the key beside it", async () => {
    await olderGuide();
    expect(button("Update guide").getAttribute("aria-keyshortcuts")).toBe("U");
  });

  it("C copies the active chunk with its file header, Shift+C the files of the open section", async () => {
    await open();
    await writeGuide();
    await press("KeyC");
    expect(next.clipboard).toHaveLength(1);
    expect(next.clipboard[0]).toMatch(/^diff --git /);
    expect(next.clipboard[0].match(/^@@ /gm)).toHaveLength(1);
    fireEvent.keyDown(document.activeElement ?? document.body, { code: "KeyC", key: "C", shiftKey: true });
    await act(async () => {});
    const inSection = screen.getAllByRole("button", { name: "Copy diff" })[0];
    await act(async () => void fireEvent.click(inSection));
    expect(next.clipboard).toHaveLength(3);
    expect(next.clipboard[1]).toBe(next.clipboard[2]);
  });

  it("The Diff view has the same copy keys", async () => {
    await open();
    await press("KeyC");
    expect(next.clipboard[0].match(/^@@ /gm)).toHaveLength(1);
    await press("KeyC", { shiftKey: true });
    expect(next.clipboard[1].startsWith("diff --git ")).toBe(true);
  });
});
