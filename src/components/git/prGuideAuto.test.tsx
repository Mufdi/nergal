// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  button,
  click,
  fail,
  generated,
  later,
  listRead,
  open,
  press,
  rightPanel,
  sectionOf,
  useClock,
  writeButton,
  writeGuide,
  ws,
} from "@/test/prGuideWorld";
import { within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { appStore } from "@/stores/jotaiStore";
import { prViewModeMapAtom } from "@/stores/prGuide";
import { describe12, openFullView, precedes, resetNextWorld, setAuto } from "@/test/prGuideNextWorld";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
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

const panelText = () => rightPanel().textContent ?? "";
const runArgs = () => ({ requestId: expect.any(String), workspaceId: ws, prNumber: 12 });

describe("The guide writes itself when its view opens", () => {
  it("Opening the guide starts one run", async () => {
    setAuto(true);
    await open();
    expect(generated()).toEqual([]);

    await press("KeyG");
    await openFullView();
    await press("KeyG");
    await press("KeyG");

    expect(generated().map((c) => c.args)).toEqual([runArgs()]);
  });

  it("The view button starts the run too", async () => {
    setAuto(true);
    await open();

    await click(button("Guide"));

    expect(generated().map((c) => c.args)).toEqual([runArgs()]);
  });

  it("G from the open file picker starts the run too", async () => {
    setAuto(true);
    await open({ row: false });
    await click(button(/Guide 12/));
    expect(generated()).toEqual([]);

    await press("KeyG");

    expect(generated().map((c) => c.args)).toEqual([runArgs()]);
  });

  it("Only the user's switch starts a run", async () => {
    setAuto(true);
    appStore.set(prViewModeMapAtom, { [`${ws}:12`]: "guide" });
    await open();
    await openFullView();
    setAuto(false);
    setAuto(true);

    expect(generated()).toEqual([]);
    expect(writeButton()).toBeTruthy();

    // The user's own switch does start one, so the setting was on all along.
    await press("KeyG");
    await press("KeyG");
    expect(generated()).toHaveLength(1);
  });

  it("An earlier guide does not start a run by itself", async () => {
    await open();
    await writeGuide();
    setAuto(true);
    later();
    listRead("bbb222");
    await press("KeyG");
    await press("KeyG");

    expect(generated()).toHaveLength(1);
    expect(button("Update guide")).toBeTruthy();
  });

  it.each([
    ["a cancelled run", async () => click(button("Cancel"))],
    ["a run that failed with timeout", async () => fail("timeout")],
  ])("A cancel or an error does not start again: %s", async (_case, end) => {
    setAuto(true);
    await open();
    await press("KeyG");
    expect(generated()).toHaveLength(1);
    await end();

    await press("KeyG");
    await press("KeyG");

    expect(generated()).toHaveLength(1);
    expect(writeButton()).toBeTruthy();
  });

  it.each([
    ["off", "AI summaries are off."],
    ["project_off", "AI summaries are disabled for this project."],
  ])("The automatic run passes the same checks: %s", async (code, words) => {
    describe12("Faster reads");
    setAuto(true);
    await open();
    await press("KeyG");
    expect(generated()).toHaveLength(1);

    await fail(code);

    const reason = within(rightPanel()).getByText(words);
    expect(precedes(reason, sectionOf("All changes"))).toBe(true);
    expect(button("Open Settings")).toBeTruthy();
    expect(panelText()).toContain("Faster reads");
    expect(panelText()).toContain("three-new");
  });
});
