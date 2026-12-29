// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  activeChunk,
  answer,
  button,
  chunk,
  click,
  diff,
  file,
  finish,
  hints,
  later,
  listRead,
  open,
  press,
  rightPanel,
  section,
  sectionOf,
  sectionTitles,
  shownChunks,
  titleButton,
  useClock,
  writeButton,
  writeGuide,
} from "@/test/prGuideWorld";
import { act, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { isDisabled, resetNextWorld } from "@/test/prGuideNextWorld";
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

const panelText = () => rightPanel().textContent ?? "";
const GENERATED = "Generated and lock files";

const reviewed = (title: string) => within(sectionOf(title)).getByRole("button", { name: "Reviewed" });
const pressed = (title: string) => reviewed(title).getAttribute("aria-pressed");

async function startRun() {
  await open();
  await press("KeyG");
  await click(writeButton());
}

async function update(head: string, result: ReturnType<typeof answer>) {
  later();
  listRead(head);
  await click(button("Update guide"));
  later();
  await finish(result);
}

describe("Generated and lock files sit apart", () => {
  it("Lock files leave the section of the model", async () => {
    const text = diff(
      file("src/a.ts", chunk("one")),
      file("pnpm-lock.yaml", chunk("two")),
      file("src-tauri/Cargo.lock", chunk("three")),
      file("web/app.min.js", chunk("four")),
    );
    backend.diffs[12] = text;
    await startRun();

    expect(sectionTitles()).toEqual(["All changes", GENERATED]);
    expect(shownChunks()).toEqual([1]);

    await finish(answer([section("Core", [1, 2]), section("Rest", [3])], { diff: text }));

    expect(sectionTitles()).toEqual(["Core", GENERATED]);
    expect(shownChunks()).toEqual([1]);
    expect(sectionOf(GENERATED).textContent).toContain("Grouped by file name only. Check them too.");
    expect(titleButton(GENERATED).getAttribute("aria-expanded")).not.toBe("true");
    await click(titleButton(GENERATED));
    expect(shownChunks()).toEqual([2, 3, 4]);
  });

  it("Names that only look generated stay", async () => {
    const names = [file("src/lock.ts", chunk("one")), file("src/generator.rs", chunk("two")), file("docs/snapshot.md", chunk("three"))];
    const text = diff(...names);
    backend.diffs[12] = text;
    await open();

    await writeGuide(answer([section("Core", [1, 2, 3])], { diff: text }));

    expect(sectionTitles()).toEqual(["Core"]);
    expect(shownChunks()).toEqual([1, 2, 3]);

    // The same names beside a real lock file, so that the rule is known to run.
    const withLock = diff(...names, file("Cargo.lock", chunk("four")));
    later();
    listRead("bbb222");
    await click(button("Update guide"));
    await finish(answer([section("Core", [1, 2, 3, 4])], { head: "bbb222", diff: withLock }));

    expect(sectionTitles()).toEqual(["Core", GENERATED]);
    expect(shownChunks()).toEqual([1, 2, 3]);
  });

  it("A pull request with only lock files", async () => {
    const text = diff(file("pnpm-lock.yaml", chunk("one")), file("Cargo.lock", chunk("two")));
    backend.diffs[12] = text;
    await startRun();

    expect(sectionTitles()).toEqual(["All changes"]);
    expect(shownChunks()).toEqual([1, 2]);
    expect(activeChunk()).toBe(1);

    await finish(answer([section("Dependencies", [1, 2])], { diff: text }));

    expect(sectionTitles()).toEqual(["Dependencies"]);
    expect(sectionOf("Dependencies").textContent).toContain("About Dependencies.");
    expect(shownChunks()).toEqual([1, 2]);
    expect(activeChunk()).toBe(1);
  });
});

describe("The reader walks the sections and marks them", () => {
  it("The bar walks the sections", async () => {
    await open();
    await writeGuide(answer([section("Core", [3]), section("Support", [1])]));

    expect(sectionTitles()).toEqual(["Core", "Support", "Other changes"]);
    expect(panelText()).toContain("Section 1 of 3");
    expect(isDisabled(button("Previous section"))).toBe(true);
    expect(isDisabled(button("Next section"))).toBe(false);

    await click(button("Next section"));
    expect(panelText()).toContain("Section 2 of 3");
    await click(button("Next section"));

    expect(panelText()).toContain("Section 3 of 3");
    expect(activeChunk()).toBe(2);
    expect(isDisabled(button("Next section"))).toBe(true);
    await click(button("Previous section"));
    expect(panelText()).toContain("Section 2 of 3");
  });

  it("V marks the open section", async () => {
    await startRun();
    // All changes takes no mark.
    expect(sectionTitles()).toEqual(["All changes"]);
    expect(within(rightPanel()).queryByRole("button", { name: "Reviewed" })).toBeNull();
    expect(hints()).not.toHaveProperty("V");
    await finish();

    expect(hints()).toMatchObject({ V: "reviewed" });
    expect(pressed("Core")).toBe("false");
    await press("KeyV");

    expect(pressed("Core")).toBe("true");
    expect(panelText()).toContain("1 of 2 reviewed");
    expect(titleButton("Core").getAttribute("aria-expanded")).toBe("true");

    await press("KeyV");
    expect(pressed("Core")).toBe("false");
    expect(panelText()).toContain("0 of 2 reviewed");

    await press("KeyV", { repeat: true });
    await press("KeyV", { ctrlKey: true });
    await press("KeyV", { shiftKey: true });
    act(() => screen.getByRole("textbox", { name: "outside" }).focus());
    await press("KeyV");
    expect(panelText()).toContain("0 of 2 reviewed");

    act(() => screen.getByRole("textbox", { name: "outside" }).blur());
    await click(titleButton("Support"));
    await click(titleButton("Core"));
    await press("KeyV");
    expect(pressed("Core")).toBe("true");
    expect(pressed("Support")).toBe("false");
  });

  it("Marks follow the same code into a new guide", async () => {
    await open();
    await writeGuide();
    await press("KeyV");
    expect(panelText()).toContain("1 of 2 reviewed");

    const moved = diff(file("b.ts", chunk("three", 40)));
    await update("bbb222", answer([section("First", [1])], { head: "bbb222", diff: moved }));

    expect(sectionTitles()).toEqual(["First"]);
    expect(pressed("First")).toBe("true");
    expect(panelText()).toContain("1 of 1 reviewed");

    // One chunk of the section was never reviewed, so the section is not.
    const wider = diff(file("a.ts", chunk("one")), file("b.ts", chunk("three")));
    await update("ccc333", answer([section("First", [2, 1])], { head: "ccc333", diff: wider }));
    expect(pressed("First")).toBe("false");

    await press("KeyV");
    const edited = diff(file("a.ts", chunk("one")), file("b.ts", { lines: ["-three-old", "+three-edited"] }));
    await update("ddd444", answer([section("First", [2]), section("Second", [1])], { head: "ddd444", diff: edited }));

    expect(pressed("First")).toBe("false");
    expect(pressed("Second")).toBe("true");
  });

  it("Files without text do not stop the walk", async () => {
    const text = diff(
      file("a.ts", chunk("one")),
      ["diff --git a/logo.png b/logo.png", "index 1..2 100644", "Binary files a/logo.png and b/logo.png differ"],
      file("pnpm-lock.yaml", chunk("two")),
    );
    backend.diffs[12] = text;
    await open();

    await writeGuide(answer([section("Core", [1])], { diff: text }));

    expect(sectionTitles()).toEqual(["Core", "Other changes", GENERATED]);
    expect(panelText()).toContain("Section 1 of 2");
    expect(panelText()).toContain("0 of 2 reviewed");
    expect(within(sectionOf("Other changes")).queryByRole("button", { name: "Reviewed" })).toBeNull();

    await press("ArrowRight", { ctrlKey: true });

    expect(titleButton(GENERATED).getAttribute("aria-expanded")).toBe("true");
    expect(panelText()).toContain("Section 2 of 2");
  });
});

describe("A section copies its own diff", () => {
  it("Copy diff of an earlier guide", async () => {
    const part = (path: string, added: string) => file(path, { lines: ["-base", added] });
    const read = diff(part("a.ts", "+kept"), part("b.ts", "+old"));
    backend.diffs[12] = diff(part("b.ts", "+new"));
    await open();
    await writeGuide(answer([section("Core", [2]), section("Support", [1])], { diff: read }));
    later();
    listRead("bbb222");
    expect(panelText()).toContain("This guide is for an earlier version.");

    await click(within(sectionOf("Core")).getByRole("button", { name: "Copy diff" }));

    expect(next.clipboard).toEqual([diff(part("b.ts", "+old"))]);
  });
});
