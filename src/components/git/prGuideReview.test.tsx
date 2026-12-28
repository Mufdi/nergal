// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  activeChunk,
  button,
  click,
  guideChunk,
  open,
  resetWorld,
  rightPanel,
  sectionTitles,
  titleButton,
  writeGuide,
} from "@/test/prGuideWorld";
import { act } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/components/terminal/terminalService")>()),
  hasTerminal: () => false,
  focusActive: () => {},
  sendSpecialKeyToActive: () => {},
  destroy: () => {},
}));

beforeEach(resetWorld);

describe("Ways between the views", () => {
  it("The view buttons stay when the diff cannot load", async () => {
    const failed = Promise.reject("boom");
    failed.catch(() => {});
    for (const number of Object.keys(backend.diffs)) backend.diffs[Number(number)] = failed as never;
    await open();
    await writeGuide();

    await click(button("Diff"));

    expect(rightPanel().textContent).toContain("boom");
    expect(button("Retry")).toBeTruthy();
    await click(button("Guide"));
    expect(sectionTitles()).toEqual(["Core", "Support"]);
  });

  it("Space presses a button that the keyboard reached", async () => {
    await open();
    await writeGuide();
    expect(activeChunk()).toBe(3);
    const user = userEvent.setup();
    act(() => titleButton("Support").focus());
    expect(document.activeElement).toBe(titleButton("Support"));

    await act(() => user.keyboard("[Space]"));

    expect(activeChunk()).toBe(1);
    await click(titleButton("Core"));
    expect(guideChunk(3)?.textContent).toContain("three-new");
  });
});
