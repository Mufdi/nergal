// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { answer, click, finish, hints, open, press, resetWorld, rightPanel, section, writeButton, ws } from "@/test/prGuideWorld";
import { act } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { prDraftMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";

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

it.each([true, false])("A description that was cut is announced: %s", async (cut) => {
  await open();
  await press("KeyG");
  await click(writeButton());

  await finish(answer([section("Core", [1])], { description_cut: cut } as never));

  expect(rightPanel().textContent!.includes("The description was too long: the model read only its start.")).toBe(cut);
});

it("An open annotation draft hides the merge key", async () => {
  await open();
  await press("KeyG");
  expect(hints()).toHaveProperty("M");

  act(() => appStore.set(prDraftMapAtom, { [`${ws}:12`]: { hunkIndex: 0, text: "x" } }));

  expect(hints()).not.toHaveProperty("M");
});
