// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  DIFF,
  activeChunk,
  answer,
  button,
  chunk,
  click,
  diff,
  file,
  finish,
  guideChunk,
  later,
  listRead,
  open,
  press,
  rightPanel,
  section,
  sectionOf,
  sectionTitles,
  shownChunks,
  useClock,
  writeButton,
  writeGuide,
} from "@/test/prGuideWorld";
import { within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PR_DIFF_TTL_MS } from "@/stores/git";
import { openFullView, resetNextWorld } from "@/test/prGuideNextWorld";
import { next } from "@/test/prGuideNextTauri";
import { backend } from "@/test/prGuideTauri";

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
const NEWER = diff(file("0new.ts", chunk("zero")), file("a.ts", chunk("one"), chunk("two", 20)), file("b.ts", chunk("three")));

async function startRun() {
  await open();
  await press("KeyG");
  await click(writeButton());
}

const allChanges = () => within(rightPanel()).queryByRole("region", { name: "All changes" });

describe("The guide never makes the reader wait", () => {
  it("The changes show while the guide is written", async () => {
    await startRun();

    expect(panelText()).toContain("Writing the guide…");
    expect(button("Cancel")).toBeTruthy();
    expect(sectionTitles()).toEqual(["All changes"]);
    expect(shownChunks()).toEqual([1, 2, 3]);
    expect(activeChunk()).toBe(1);
    expect(guideChunk(3)?.textContent).toContain("three-new");

    await press("KeyJ");

    expect(activeChunk()).toBe(2);
  });

  it.each([
    ["without a key press", [] as string[], 1, 3],
    ["after j", ["KeyJ"], 2, 2],
  ])("The place stays when the guide arrives: %s", async (_case, keys, before, after) => {
    await startRun();
    for (const key of keys) await press(key);
    expect(sectionTitles()).toEqual(["All changes"]);
    expect(activeChunk()).toBe(before);

    await finish();

    expect(activeChunk()).toBe(after);
    expect(allChanges()).toBeNull();
  });

  it.each([
    ["the same lines", NEWER, 3, "two-new"],
    [
      "other lines in that chunk",
      diff(file("0new.ts", chunk("zero")), file("a.ts", chunk("one"), { at: 20, lines: ["-two-old", "+two-other"] }), file("b.ts", chunk("three"))),
      4,
      "three-new",
    ],
  ])("The place is found by its lines: the guide's diff has %s", async (_case, read, expected, line) => {
    await startRun();
    await press("KeyJ");
    expect(activeChunk()).toBe(2);

    await press("Backspace");
    await finish(answer([section("Core", [4]), section("Support", [1, 2, 3])], { diff: read }));
    await click(button(/Guide 12/));

    expect(activeChunk()).toBe(expected);
    expect(guideChunk(expected)?.textContent).toContain(line);
  });

  it("A refresh keeps the place", async () => {
    await startRun();
    await press("KeyJ");
    expect(activeChunk()).toBe(2);
    backend.diffs[12] = NEWER;
    later(PR_DIFF_TTL_MS + 1);

    const view = await openFullView();

    expect(activeChunk(view)).toBe(3);
    expect(guideChunk(3, view)?.textContent).toContain("two-new");
    expect(shownChunks(view)).toEqual([1, 2, 3, 4]);
    expect(activeChunk()).toBe(2);
    expect(guideChunk(2)?.textContent).toContain("two-new");
    expect(shownChunks()).toEqual([1, 2, 3]);
    expect(panelText()).not.toContain("zero-new");
  });

  it("An update opens at the first chunk", async () => {
    await open();
    await writeGuide();
    await press("KeyJ");
    expect(activeChunk()).toBe(1);
    later();
    listRead("bbb222");
    await click(button("Update guide"));
    expect(allChanges()).toBeNull();
    later();

    await finish(answer(undefined, { head: "bbb222", diff: DIFF }));

    expect(activeChunk()).toBe(3);
  });

  it("The diff fails while the guide is written", async () => {
    next.diffError = "boom";
    await open();
    await press("KeyG");

    expect(panelText()).toContain("boom");
    expect(button("Retry")).toBeTruthy();

    await click(writeButton());
    expect(panelText()).toContain("Writing the guide…");
    expect(panelText()).toContain("boom");

    await finish();

    expect(sectionTitles()).toEqual(["Core", "Support"]);
    expect(sectionOf("Core").textContent).toContain("three-new");
    expect(panelText()).not.toContain("boom");
  });

  it("The diff loads while the guide is written", async () => {
    next.holdDiff = true;
    await open();
    await press("KeyG");

    expect(panelText()).toContain("Loading PR #12");
    await click(writeButton());
    await finish();

    expect(sectionTitles()).toEqual(["Core", "Support"]);
  });
});
