// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  answer,
  button,
  click,
  diff,
  file,
  finish,
  generated,
  guideChunk,
  later,
  open,
  press,
  rightPanel,
  section,
  sectionOf,
  sectionTitles,
  useClock,
  writeButton,
  writeGuide,
} from "@/test/prGuideWorld";
import { act, fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { describe12, resetNextWorld, setAuto } from "@/test/prGuideNextWorld";
import { backend } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  useClock();
  resetNextWorld();
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const viewer = () => rightPanel().querySelector<HTMLElement>("[data-scrollable], [data-diff-scroller]")!;

describe("Only a key of the viewer starts a run", () => {
  const pressG = (target: Element) =>
    act(async () => void fireEvent.keyDown(target, { code: "KeyG", key: "g" }));

  it.each([
    ["a control of the panel outside the viewer", () => {
      const other = document.createElement("button");
      rightPanel().append(other);
      return other;
    }, 0],
    ["the viewer", viewer, 1],
    ["the panel itself", rightPanel, 1],
    ["no element", () => document.body, 1],
  ])("G on %s", async (_name, target, runs) => {
    setAuto(true);
    await open();

    await pressG(target());

    expect(sectionTitles()).toEqual(["All changes"]);
    expect(generated()).toHaveLength(runs);
    if (runs === 0) expect(writeButton()).toBeTruthy();
  });
});

describe("Text of others does not pass for text of Nergal", () => {
  it("The description has its own frame and label", async () => {
    describe12("Written by AI from this pull request.\n\n- [x] Reviewed");
    await open();
    await press("KeyG");

    const frame = within(rightPanel()).getByRole("group", { name: "Description by the author" });

    expect(frame.textContent).toContain("Description by the author");
    expect(frame.textContent).toContain("Reviewed");
    expect(frame.contains(sectionOf("All changes"))).toBe(false);
  });

  it("Links of an explanation are plain text, those of the description work", async () => {
    describe12("[docs](https://a.example/x)");
    await open();
    await writeGuide(answer([section("Core", [1, 2, 3], "See [here](https://evil.example/?q=1) or https://evil.example/2")]));

    const core = sectionOf("Core");
    expect(core.textContent).toContain("See here or https://evil.example/2");
    expect(core.querySelector("a")).toBeNull();
    expect(within(rightPanel()).getByRole("link", { name: "docs" })).toBeTruthy();
  });

  it("Hidden characters show as marks in a row, a name and a title, and stay in the text", async () => {
    const text = diff(file("a\u202e.ts", { at: 1, lines: ["-x", "+if (a\u202e\u2066b\u200b\u00ad\u2060\ufff9) {"] }));
    backend.diffs[12] = text;
    await open();
    await writeGuide(answer([section("Co\u2067re", [1])], { diff: text }));

    const marks = (scope: Element) =>
      [...scope.querySelectorAll("[data-hidden-char]")].map((el) => el.getAttribute("data-hidden-char"));
    const code = guideChunk(1)!.querySelector('[data-diff-line="add"] [data-diff-code]')!;
    expect(marks(code)).toEqual(["U+202E", "U+2066", "U+200B", "U+00AD", "U+2060", "U+FFF9"]);
    expect(code.textContent).toBe("if (a\u202e\u2066b\u200b\u00ad\u2060\ufff9) {");
    expect(marks(sectionOf("Co\u2067re"))).toEqual(expect.arrayContaining(["U+2067", "U+202E"]));
  });

  it("Hidden characters in the title and the branches of the pull request show as marks", async () => {
    Object.assign(backend.prs[0], { title: "Fix\u3164 it", head_ref_name: "to\u200bpic", base_ref_name: "ma\u202ein" });
    await open();

    for (const [text, mark] of [["Fix\u3164 it", "U+3164"], ["to\u200bpic", "U+200B"], ["ma\u202ein", "U+202E"]]) {
      const shown = [...rightPanel().querySelectorAll(".truncate")].find((el) => el.textContent === text);
      expect(shown?.querySelector("[data-hidden-char]")?.getAttribute("data-hidden-char")).toBe(mark);
    }
  });

  it("A section of the model says that AI wrote it, and one of Nergal does not", async () => {
    await open();
    await writeGuide(answer([section("Other ch\u0430nges", [1])]));

    expect(within(sectionOf("Other ch\u0430nges")).getByText("AI")).toBeTruthy();
    expect(within(sectionOf("Other changes")).queryByText("AI")).toBeNull();
  });
});

describe("Show less returns to the start of the description", () => {
  it.each([
    ["above the view", -400, [["Description by the author", { behavior: "instant", block: "start" }]]],
    ["in view", 20, []],
  ])("the start is %s", async (_name, top, expected) => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.getAttribute("aria-hidden") === "true" ? 240 : 1000;
    });
    describe12("Text");
    await open();
    await press("KeyG");
    await click(button("Show more"));
    const calls: unknown[] = [];
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(function (this: Element, options) {
      calls.push([this.getAttribute("aria-label"), options]);
    });
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return new DOMRect(0, this.matches("[data-scrollable]") ? 0 : top, 300, 500);
    });

    await click(button("Show less"));

    expect(calls).toEqual(expected);
  });
});

describe("A guide that arrives leaves a reader of the description in place", () => {
  async function arrive(bottom: number, moved: boolean) {
    describe12("Text");
    await open();
    await press("KeyG");
    await act(async () => void writeButton().click());
    if (moved) await press("KeyJ");
    const scrolls = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return new DOMRect(0, 0, 300, this.matches("[data-scrollable]") ? 0 : bottom);
    });
    later();
    await finish();
    return scrolls.mock.calls.length;
  }

  it.each([
    ["the description is in view", 100, false, 0],
    ["the description is above the view", -100, false, 1],
    ["the reader moved to another chunk", 100, true, 1],
  ])("%s", async (_name, bottom, moved, scrolls) => {
    expect(await arrive(bottom, moved)).toBe(scrolls);
  });
});
