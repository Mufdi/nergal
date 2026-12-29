// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  CORE,
  SUPPORT,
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
  open,
  press,
  resetWorld,
  rightPanel,
  rowSign,
  section,
  sectionOf,
  sectionTitles,
  shownChunks,
  titleButton,
  writeButton,
  writeGuide,
  ws,
} from "@/test/prGuideWorld";
import { screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";
import { prAnnotationsMapAtom } from "@/stores/git";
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

beforeEach(resetWorld);

const panelText = () => rightPanel().textContent ?? "";

describe("The diff reader", () => {
  it("A changed line that looks like a header shows", async () => {
    const sql = diff(file("q.sql", { lines: [" keep", "--- old note", "+++ x"] }));
    backend.diffs[12] = sql;
    await open();

    expect(diffAt()).toContain("q.sql");
    expect(rowSign("-- old note")).toBe("-");
    expect(rowSign("++ x")).toBe("+");
    expect(within(rightPanel()).getByText("+1")).toBeTruthy();
    expect(within(rightPanel()).getByText("-1")).toBeTruthy();

    await writeGuide(answer([section("Query", [1])], { diff: sql }));

    expect(diffAt()).toBeNull();
    expect(rowSign("-- old note")).toBe("-");
    expect(rowSign("++ x")).toBe("+");
    expect(sectionOf("Query").textContent).toContain("+1");
    expect(sectionOf("Query").textContent).toContain("-1");
  });
});

describe("The Guide view", () => {
  it("The guide shows sections in reading order", async () => {
    await open();

    await writeGuide();

    expect(button("Guide").getAttribute("aria-pressed")).toBe("true");
    expect(button("Diff").getAttribute("aria-pressed")).toBe("false");
    expect(sectionTitles()).toEqual(["Core", "Support"]);
    expect(sectionOf("Core").textContent).toContain(CORE.explanation);
    expect(sectionOf("Support").textContent).toContain(SUPPORT.explanation);
    expect(titleButton("Core").getAttribute("aria-expanded")).toBe("true");
    expect(titleButton("Support").getAttribute("aria-expanded")).not.toBe("true");
    const core = sectionOf("Core").textContent ?? "";
    expect(core.indexOf("b.ts")).toBeGreaterThanOrEqual(0);
    expect(core.indexOf("b.ts")).toBeLessThan(core.indexOf("three-new"));
    const support = sectionOf("Support").textContent ?? "";
    expect(support).toContain("a.ts");
    expect(support).toContain("+2");
    expect(support).toContain("-2");
    expect(shownChunks()).toEqual([3]);
    expect(panelText()).not.toMatch(/one-new|two-new/);
    expect(panelText()).toContain("Written by AI from this pull request. Check the code.");
  });

  it("Opening the guide costs nothing", async () => {
    await open();

    await press("KeyG");

    expect(writeButton()).toBeTruthy();
    expect(panelText()).toContain(
      "Sends the title, description and diff of this pull request to your AI summaries model.",
    );
    expect(generated()).toEqual([]);

    await click(writeButton());

    expect(generated().map((call) => call.args)).toEqual([
      { requestId: expect.any(String), workspaceId: ws, prNumber: 12 },
    ]);
    expect(within(rightPanel()).getByRole("status")).toBeTruthy();
  });

  it("The guide has no annotations", async () => {
    appStore.set(prAnnotationsMapAtom, { [`${ws}:12`]: [{ id: "x", hunkIndex: 2, text: "saved note" }] });
    const user = await open();
    // The same two keys do act in the Diff view.
    await press("KeyR", { ctrlKey: true, shiftKey: true });
    expect(callsOf("deliver_prompt_to_session")).toHaveLength(1);
    await writeGuide();
    expect(guideChunk(3)?.getAttribute("aria-current")).toBe("true");

    await press("KeyA");
    await user.keyboard("{Control>}{Shift>}r{/Shift}{/Control}");
    await press("KeyR", { ctrlKey: true, shiftKey: true });

    expect(screen.queryByPlaceholderText(/What should change/)).toBeNull();
    expect(callsOf("deliver_prompt_to_session")).toHaveLength(1);
    expect(panelText()).not.toContain("saved note");
    expect(panelText()).not.toMatch(/annotation|Apply with Agent/i);
    expect(panelText()).toContain("three-new");
  });
});

describe("The guide never hides a change", () => {
  it("Unknown, repeated and missing chunks", async () => {
    const four = diff(file("a.ts", chunk("one"), chunk("two", 20), chunk("three", 40), chunk("four", 60)));
    backend.diffs[12] = four;
    await open();

    await writeGuide(
      answer([section("A", [1, 9, 1]), section("B", [1, 2]), section("C", [1])], { diff: four }),
    );

    expect(sectionTitles()).toEqual(["A", "B", "Other changes"]);
    expect(shownChunks()).toEqual([1]);
    await click(titleButton("B"));
    expect(shownChunks()).toEqual([2]);
    await click(titleButton("Other changes"));
    expect(shownChunks()).toEqual([3, 4]);
  });

  it("Every file is named", async () => {
    const all = diff(
      file("a.ts", chunk("one")),
      file('"caf\\303\\251.ts"', chunk("two")),
      ["diff --git a/logo.png b/logo.png", "index 1..2 100644", "Binary files a/logo.png and b/logo.png differ"],
      ["diff --git a/old.ts b/new.ts", "similarity index 100%", "rename from old.ts", "rename to new.ts"],
    );
    await open();

    await writeGuide(answer([section("All", [1, 2])], { diff: all }));

    expect(sectionTitles()).toEqual(["All", "Other changes"]);
    expect(shownChunks()).toEqual([1, 2]);
    const text = sectionOf("All").textContent ?? "";
    const body = text.slice(text.indexOf("About All."));
    expect(body.indexOf("a.ts")).toBeGreaterThanOrEqual(0);
    expect(body.indexOf("a.ts")).toBeLessThan(body.indexOf("one-new"));
    expect(body.slice(body.indexOf("one-new"), body.indexOf("two-new"))).toContain("caf");
    expect(sectionOf("Other changes").textContent).toContain("logo.png");
    expect(sectionOf("Other changes").textContent).toContain("new.ts");
  });
});

describe("The answer and what the model read", () => {
  it("Explanations pass the markdown rules", async () => {
    await open();

    await writeGuide(
      answer([section("<img src=x>", [1], "![x](https://evil.example/p) <b>hi</b>")]),
    );

    const first = sectionOf("<img src=x>");
    expect(titleButton("<img src=x>").textContent).toContain("<img src=x>");
    expect(within(first).getByRole("button", { name: "[image: x — click to load]" })).toBeTruthy();
    expect(rightPanel().querySelector("img")).toBeNull();
    expect(rightPanel().querySelector("b")).toBeNull();
  });

  it.each([
    ["off", "AI summaries are off."],
    ["project_off", "AI summaries are disabled for this project."],
    ["needs_tool_free", "The guide needs Claude Code or an API key."],
    ["not_configured", "The AI summaries model is not set up."],
  ])("Each refusal shows its reason: %s", async (code, words) => {
    await open();
    await press("KeyG");
    await click(writeButton());

    await fail(code);

    expect(panelText()).toContain(words);
    expect(writeButton()).toBeTruthy();
    expect(appStore.get(settingsOpenAtom)).toBe(false);
    await click(button("Open Settings"));
    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsSectionRequestAtom)).toBe("ai-model");
  });

  // The view half of the backend scenarios that quote what the view reads.
  it.each([
    ["Bad answers are rejected", "bad_answer", "The model did not return a usable guide."],
    ["Pull requests that cannot have a guide", "empty", "This pull request has no text changes to explain."],
    ["Pull requests that cannot have a guide", "too_large", "This pull request is too large for a guide."],
    ["A run without an answer ends", "timeout", "The model took too long. Try again."],
    ["The pull request moves while it is read", "moved", "The pull request changed while Nergal read it. Try again."],
  ])("%s: the view reads the words of %s", async (_scenario, code, words) => {
    await open();
    await press("KeyG");
    await click(writeButton());

    await fail(code);

    expect(panelText()).toContain(words);
    expect(writeButton()).toBeTruthy();
    expect(within(rightPanel()).queryByRole("button", { name: "Open Settings" })).toBeNull();
  });

  it("Chunks that the model did not read are marked", async () => {
    await open();
    await press("KeyG");
    await click(writeButton());

    await finish(answer([section("Core", [1, 2, 3])], { partly_read: [2], not_read: [3] }));

    expect(panelText()).toContain("The model read 1 of 3 chunks in full.");
    expect(sectionTitles()).toEqual(["Core", "Other changes"]);
    expect(shownChunks()).toEqual([1, 2]);
    expect(guideChunk(1)?.textContent).not.toMatch(/read by the model/);
    expect(guideChunk(2)?.textContent).toContain("partly read by the model");
    await click(titleButton("Other changes"));
    expect(shownChunks()).toEqual([3]);
    expect(guideChunk(3)?.textContent).toContain("not read by the model");
  });
});
