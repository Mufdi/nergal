// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  CORE,
  HEAD,
  SUPPORT,
  activeChunk,
  answer,
  button,
  chunk,
  click,
  diff,
  diffAt,
  fail,
  file,
  finish,
  generated,
  guideChunk,
  later,
  listRead,
  open,
  press,
  resetWorld,
  rightPanel,
  section,
  sectionTitles,
  shownChunks,
  titleButton,
  useClock,
  writeButton,
  writeGuide,
  ws,
} from "@/test/prGuideWorld";
import { act, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PR_DIFF_TTL_MS, prAnnotationsMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { backend, callsOf } from "@/test/prGuideTauri";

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

beforeEach(() => {
  useClock();
  resetWorld();
});
afterEach(() => {
  vi.useRealTimers();
});

const panelText = () => rightPanel().textContent ?? "";
const EARLIER = "This guide is for an earlier version.";

const focusInContent = () => {
  const content = rightPanel().querySelector("[data-scrollable]");
  return content !== null && content.contains(document.activeElement);
};

describe("Focus and the Diff view during a run", () => {
  it("The end of a run leaves the focus alone", async () => {
    const user = await open();
    await press("KeyG");
    await click(writeButton());

    await user.click(button("Cancel"));

    expect(callsOf("cancel_pr_guide").map((call) => call.args.requestId)).toEqual([generated()[0].args.requestId]);
    expect(writeButton()).toBeTruthy();
    expect(focusInContent()).toBe(true);

    await user.click(writeButton());
    const outside = screen.getByRole("textbox", { name: "outside" });
    act(() => outside.focus());
    await finish();

    expect(sectionTitles()).toEqual(["Core", "Support"]);
    expect(document.activeElement).toBe(outside);
  });

  it("A run does not touch the Diff view", async () => {
    appStore.set(prAnnotationsMapAtom, { [`${ws}:12`]: [{ id: "x", hunkIndex: 2, text: "saved note" }] });
    const user = await open();
    await press("KeyG");
    await click(writeButton());
    await press("KeyG");
    await press("ArrowRight", { ctrlKey: true });
    expect(diffAt()).toBe("b.ts 1/1");
    await user.keyboard("a");
    const draft = () => screen.getByPlaceholderText(/What should change/) as HTMLTextAreaElement;
    await user.type(draft(), " and more");
    const rows = () => within(rightPanel()).getByRole("region", { name: /diff for b\.ts/ }).textContent;
    const before = rows();
    const reads = callsOf("get_pr_diff").length;

    later();
    await finish(
      answer([section("Newer", [1])], { head: "bbb222", diff: diff(file("b.ts", chunk("newer"))) }),
    );

    expect(rows()).toBe(before);
    expect(draft().value).toBe("saved note and more");
    expect(appStore.get(prAnnotationsMapAtom)[`${ws}:12`]).toEqual([{ id: "x", hunkIndex: 2, text: "saved note" }]);
    expect(callsOf("get_pr_diff")).toHaveLength(reads);
    await click(button("Guide"));
    expect(sectionTitles()).toEqual(["Newer"]);
    expect(panelText()).toContain("newer-new");
  });
});

describe("A guide belongs to one head commit", () => {
  it("A new head marks the guide as earlier", async () => {
    await open();
    await writeGuide();
    expect(panelText()).not.toContain(EARLIER);

    later();
    listRead("bbb222");

    expect(panelText()).toContain(EARLIER);
    expect(generated()).toHaveLength(1);
    // A reopen past the diff TTL refreshes the Diff view with a diff that lost chunk 3.
    backend.diffs[12] = diff(file("a.ts", chunk("one"), chunk("two", 20)));
    later(PR_DIFF_TTL_MS + 1);
    await press("Backspace");
    await click(button(/Guide 12/));
    expect(callsOf("get_pr_diff")).toHaveLength(2);
    expect(activeChunk()).toBe(3);
    expect(guideChunk(3)?.textContent).toContain("three-new");

    await click(button("Update guide"));
    listRead(HEAD);
    later();
    await finish(answer([section("Fresh", [1])], { head: "bbb222" }));

    expect(sectionTitles()).toEqual(["Fresh", "Other changes"]);
    expect(panelText()).not.toContain(EARLIER);
  });

  it("A failed update keeps the guide", async () => {
    await open();
    await writeGuide();
    later();
    listRead("bbb222");
    await click(button("Update guide"));
    expect(sectionTitles()).toEqual(["Core", "Support"]);

    await fail("bad_answer");

    expect(sectionTitles()).toEqual(["Core", "Support"]);
    expect(panelText()).toContain(CORE.explanation);
    expect(panelText()).toContain(SUPPORT.explanation);
    expect(panelText()).toContain("three-new");
    expect(panelText()).toContain("The model did not return a usable guide.");
    expect(panelText()).toContain(EARLIER);
  });
});

describe("The Guide view renders a bounded part", () => {
  it("A large section starts collapsed", async () => {
    const big = (name: string, at: number) => ({
      at,
      lines: Array.from({ length: 1000 }, (_, i) => `+${name}-${i}`),
    });
    const text = diff(file("big.ts", big("first", 1), big("second", 2000), big("third", 4000)));
    await open();

    await writeGuide(answer([section("Big", [1, 2, 3])], { diff: text }));

    expect(guideChunk(1)?.textContent).toContain("first-999");
    expect(guideChunk(2)?.textContent).toContain("1000 lines");
    expect(guideChunk(3)?.textContent).toContain("1000 lines");
    expect(panelText()).not.toMatch(/second-0|third-0/);

    await press("KeyJ");
    await press("Space");

    expect(guideChunk(2)?.textContent).toContain("second-999");
  }, 30_000);

  it("A section with many chunks has pages", async () => {
    const chunks = Array.from({ length: 251 }, (_, i) => chunk(`c${i + 1}`, 1 + i * 10));
    const text = diff(file("many.ts", ...chunks));
    await open();
    // Chunk 1 goes to section A, so the nth chunk of "Other changes" is number n + 1.
    await writeGuide(answer([section("A", [1])], { diff: text }));
    await click(titleButton("Other changes"));
    for (let i = 1; i < 100; i++) await press("KeyJ");
    expect(activeChunk()).toBe(101);
    expect(shownChunks()).toHaveLength(100);

    await press("KeyJ");

    expect(panelText()).toContain("Chunks 101 to 200 of 250");
    expect(activeChunk()).toBe(102);

    await click(button("Next chunks"));
    expect(activeChunk()).toBe(202);
    await press("KeyK");
    expect(activeChunk()).toBe(201);
    expect(panelText()).toContain("Chunks 101 to 200 of 250");

    await click(button("Previous chunks"));
    expect(activeChunk()).toBe(2);
  }, 60_000);
});
