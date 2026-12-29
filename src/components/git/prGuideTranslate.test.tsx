// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  answer,
  button,
  click,
  finish,
  fullView,
  later,
  listRead,
  open,
  press,
  rightPanel,
  section,
  useClock,
  writeGuide,
} from "@/test/prGuideWorld";
import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PR_DIFF_TTL_MS } from "@/stores/git";
import {
  answerTranslations,
  describe12,
  focusFileList,
  leaderJ,
  listUpdated,
  openFullView,
  resetNextWorld,
  sentPassages,
} from "@/test/prGuideNextWorld";
import { next } from "@/test/prGuideNextTauri";
import { backend, callsOf } from "@/test/prGuideTauri";
import { chunk, diff, file } from "@/test/prGuideWorld";
import { lineTexts } from "@/test/diffWorld";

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
const textOf = (el: HTMLElement) => el.textContent ?? "";
const CHANGED = "The document changed. Showing the original.";
const SPANISH = {
  "Faster reads": "Lecturas más rápidas",
  Core: "Núcleo",
  "The new cache": "La nueva caché",
};
const GUIDE = () => answer([section("Core", [1, 2, 3], "The new cache")]);

async function guideWithDescription() {
  describe12("Faster reads");
  await open();
  await writeGuide(GUIDE());
}

async function translate() {
  await click(button("Translate"));
  await answerTranslations(SPANISH);
}

function expectSpanish(text: string) {
  expect(text).toContain("Lecturas más rápidas");
  expect(text).toContain("Núcleo");
  expect(text).toContain("La nueva caché");
  expect(text).not.toMatch(/Faster reads|The new cache/);
}

describe("The guide can be translated", () => {
  it("One press translates the text of the guide", async () => {
    await guideWithDescription();
    const lines = lineTexts(rightPanel());
    expect(lines.length).toBeGreaterThan(0);

    await translate();

    expect([...sentPassages()].sort()).toEqual(Object.keys(SPANISH).sort());
    expectSpanish(panelText());
    expect(lineTexts(rightPanel())).toEqual(lines);
    expect(panelText()).toContain("b.ts");

    await click(button("Translate"));

    expect(panelText()).toContain("Faster reads");
    expect(panelText()).toContain("The new cache");
    expect(panelText()).toContain("Core");
    expect(panelText()).not.toMatch(/Núcleo|La nueva caché|Lecturas/);
  });

  it("A translated title shows as plain text", async () => {
    await guideWithDescription();

    await click(button("Translate"));
    await answerTranslations({ ...SPANISH, Core: "**Núcleo**" });

    expect(panelText()).toContain("**Núcleo**");
  });

  it("A new guide shows its original text", async () => {
    await guideWithDescription();
    later();
    listRead("bbb222");
    await translate();
    expectSpanish(panelText());

    await click(button("Update guide"));
    later();
    await finish(answer([section("Core", [1, 2, 3], "Another explanation")], { head: "bbb222" }));

    expect(panelText()).toContain("Another explanation");
    expect(panelText()).toContain("Faster reads");
    expect(panelText()).not.toMatch(/Núcleo|La nueva caché/);
    expect(panelText()).toContain(CHANGED);
  });

  it.each(["viewer", "file list"])("The shortcut counts once in the full view: focus in the %s", async (where) => {
    await guideWithDescription();
    await openFullView();
    if (where === "file list") await focusFileList(fullView());

    await leaderJ();
    await answerTranslations(SPANISH);

    expect(callsOf("translation_language")).toHaveLength(1);
    expect(callsOf("cancel_translation")).toEqual([]);
    expect([...sentPassages()].sort()).toEqual(Object.keys(SPANISH).sort());
    expectSpanish(textOf(fullView()));
    expectSpanish(panelText());
  });

  it("The shortcut counts once in the full view: two diffs and no guide", async () => {
    describe12("Faster reads");
    await open();
    await press("KeyG");
    backend.diffs[12] = diff(file("0new.ts", chunk("zero")), file("a.ts", chunk("one")));
    later(PR_DIFF_TTL_MS + 1);
    await openFullView();
    expect(textOf(fullView())).toContain("zero-new");
    expect(panelText()).not.toContain("zero-new");

    await leaderJ();
    await answerTranslations(SPANISH);

    expect(callsOf("translation_language")).toHaveLength(1);
    expect(sentPassages()).toEqual(["Faster reads"]);
    expect(textOf(fullView())).toContain("Lecturas más rápidas");
    expect(panelText()).toContain("Lecturas más rápidas");
  });

  it("An open code fence hides nothing", async () => {
    describe12("Text\n\n```\nnever closed");
    await open();
    await writeGuide(GUIDE());

    await translate();

    expect([...sentPassages()].sort()).toEqual(["Core", "Text", "The new cache"]);
    expect(panelText()).toContain("Núcleo");
    expect(panelText()).toContain("La nueva caché");
    expect(panelText()).toContain("never closed");
  });

  it("A description too complex to show is not sent", async () => {
    describe12(`${">".repeat(20_000)} deep`);
    await open();
    await writeGuide(GUIDE());
    expect(panelText()).toContain("This description is too complex to show.");

    await translate();

    expect([...sentPassages()].sort()).toEqual(["Core", "The new cache"]);
    expect(panelText()).toContain("Núcleo");
    expect(panelText()).toContain("La nueva caché");
  }, 30_000);

  it.each(["brings the same text", "fails"])("An update without a new description changes nothing: the read %s", async (how) => {
    describe12("Faster reads");
    await open();
    await press("KeyG");
    await translate();
    expect(panelText()).toContain("Lecturas más rápidas");

    next.holdDescription = true;
    later();
    listUpdated("2026-12-27T00:00:00Z");
    await act(async () => {});

    expect(callsOf("get_pr_description")).toHaveLength(2);
    expect(panelText()).toContain("Lecturas más rápidas");

    await act(async () => {
      const read = next.heldDescriptions[0];
      if (how === "fails") read.reject("gh failed");
      else read.resolve({ body: "Faster reads", cut: false });
    });

    expect(panelText()).toContain("Lecturas más rápidas");
    expect(panelText()).not.toContain(CHANGED);
    expect(panelText()).not.toContain("Faster reads");
  });
});
