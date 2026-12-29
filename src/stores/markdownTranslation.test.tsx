// @vitest-environment happy-dom
import { createWorld, SESSION, type World } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { describe, expect, it } from "vitest";

const CHANGED = "The document changed. Showing the original.";
const WRITES = /write|save_file|save_plan/;

async function planWorld(content: string) {
  const world = await createWorld();
  await world.openPlan(content);
  return world;
}

/// `count` different paragraphs of exactly `length` characters.
function paragraphs(count: number, length: number): string {
  return Array.from({ length: count }, (_, i) => `p${i} `.padEnd(length, "word ").slice(0, length - 1) + "x").join(
    "\n\n",
  );
}

const pressed = (world: World) => world.translateButton()?.getAttribute("aria-pressed");
const openSettings = (world: World) => world.textButton("Open Settings");
const upper = (passage: string) => passage.toUpperCase();

describe("toggle and memory", () => {
  it("The button shows the translation and returns to the original", async () => {
    const world = await planWorld("# Goal\n\nRun the tests.");
    expect(pressed(world)).toBe("false");

    await world.translate();
    expect(world.sent(0).args).toEqual({
      requestId: expect.any(String),
      sessionId: SESSION,
      language: "Spanish",
      passages: ["Goal", "Run the tests."],
    });
    await world.answer(0, { Goal: "Objetivo", "Run the tests.": "Ejecuta las pruebas." });

    expect(world.visible("h1").map((h) => h.textContent)).toEqual(["Objetivo"]);
    expect(world.blocks()).toContain("Ejecuta las pruebas.");
    expect(world.blocks()).not.toContain("Run the tests.");
    expect(world.notices()).toContain("AI translation (Spanish)");
    expect(pressed(world)).toBe("true");

    await world.translate();

    expect(world.visible("h1").map((h) => h.textContent)).toEqual(["Goal"]);
    expect(world.blocks()).toContain("Run the tests.");
    expect(world.notices()).toBe("");
    expect(pressed(world)).toBe("false");
    expect(backend.calls.filter((c) => WRITES.test(c.cmd))).toEqual([]);
  });

  it("A translation in memory costs nothing", async () => {
    const world = await planWorld("Run the tests.");
    await world.translate();
    await world.answer(0, { "Run the tests.": "Ejecuta las pruebas." });
    await world.translate();
    expect(world.blocks()).toContain("Run the tests.");

    await world.translate();
    expect(world.blocks()).toContain("Ejecuta las pruebas.");
    expect(backend.requests).toHaveLength(1);

    backend.language = "French";
    await world.translate();
    await world.translate();

    expect(backend.requests.map((r) => r.args.language)).toEqual(["Spanish", "French"]);
  });

  it("At most 20 translated documents stay in memory", async () => {
    const world = await planWorld("doc 1");
    for (let i = 1; i <= 21; i += 1) {
      await world.setPlan(`doc ${i}`);
      await world.translate();
      await world.answer(i - 1, upper);
    }

    await world.setPlan("doc 3");
    await world.translate();
    expect(world.blocks()).toContain("DOC 3");
    expect(backend.requests).toHaveLength(21);

    await world.setPlan("doc 1");
    await world.translate();
    expect(backend.requests).toHaveLength(22);
  }, 30_000);

  it("A document without prose sends nothing", async () => {
    const world = await planWorld("```\nlet a = 1;\n```");

    await world.translate();

    expect(world.notices()).toContain("Nothing to translate in this document.");
    expect(backend.called("translate_passages")).toEqual([]);
  });
});

describe("errors", () => {
  it("A lost mark keeps the original", async () => {
    const world = await planWorld("Alpha\n\nUse `x` now");
    await world.translate();
    expect(world.sent(0).args.passages).toEqual(["Alpha", "Use ⟦1⟧ now"]);

    await world.answer(0, { Alpha: "Alfa", "Use ⟦1⟧ now": "Usa ahora" });

    expect(world.notices()).toContain("1 of 2 passages could not be translated. Press translate to retry them.");
    expect(world.blocks()).toContain("Alpha");
    expect(world.blocks()).toContain("Use x now");

    await world.translate();
    expect(world.sent(1).args.passages).toEqual(["Use ⟦1⟧ now"]);
    await world.answer(1, { "Use ⟦1⟧ now": "Usa ⟦1⟧ ahora" });

    expect(world.blocks()).toContain("Alfa");
    expect(world.blocks()).toContain("Usa x ahora");
  });

  it("An answer that is not the requested format is an error", async () => {
    const world = await planWorld("Alpha\n\nBravo");
    await world.translate();

    await world.fail(0, "bad_answer", "Sorry, I cannot do that.");

    expect(world.notices()).toContain("The model did not return a usable translation.");
    expect(world.blocks()).toEqual(["Alpha", "Bravo"]);
  });

  it("Summaries off sends nothing", async () => {
    const world = await planWorld("Alpha");
    await world.translate();
    await world.fail(0, "off");

    expect(world.notices()).toContain("Translation uses the AI summaries model, and AI summaries are off.");
    expect(world.blocks()).toContain("Alpha");
    expect(backend.requests).toHaveLength(1);
    await world.click(openSettings(world), "Open Settings");

    expect(appStore.get(settingsOpenAtom)).toBe(true);
    expect(appStore.get(settingsSectionRequestAtom)).toBe("ai-model");
  });

  it("A disabled project sends nothing", async () => {
    const world = await planWorld("Alpha");
    await world.translate();
    await world.fail(0, "project_off");

    expect(world.notices()).toContain("AI summaries are disabled for this project.");
    expect(openSettings(world)).not.toBeNull();
    expect(backend.requests).toHaveLength(1);
  });

  it("An agent that keeps tools is refused", async () => {
    const world = await planWorld("Alpha");
    await world.translate();
    await world.fail(0, "needs_tool_free");

    expect(world.notices()).toContain(
      "Translation needs Claude Code or an API key. Set the summary command to claude in Settings.",
    );
    expect(openSettings(world)).not.toBeNull();
  });

  it("Each failure has its own notice", async () => {
    const failures: [string, string, boolean][] = [
      ["not_configured", "The AI summaries model is not fully set up.", true],
      ["busy", "Other AI calls are still running. Press translate to retry.", false],
      ["bad_language", "The translation language in Settings is not valid.", true],
      ["no_session", "This session is not available.", false],
      ["timeout", "The model took too long. Press translate to retry.", false],
    ];
    for (const [code, text, settings] of failures) {
      const world = await planWorld("Alpha");
      await world.translate();
      await world.fail(0, code);
      expect(world.notices(), code).toContain(text);
      expect(openSettings(world) !== null, code).toBe(settings);
    }

    const world = await planWorld("Alpha");
    await world.translate();
    await world.fail(0, "failed", "summarizer agent exited 1: not logged in");
    expect(world.notices()).toMatch(/Translation failed:.*not logged in/);
  });

  it("A failed request keeps the passages of the other one", async () => {
    const world = await planWorld(paragraphs(10, 2000));
    await world.translate();
    await world.fail(0, "busy");
    for (let i = 1; i < 4; i += 1) await world.answer(i, upper);
    expect(backend.requests).toHaveLength(4);

    await world.translate();
    for (let i = 4; i < 11; i += 1) await world.answer(i, upper);

    const retried = backend.requests.slice(4).flatMap((r) => r.args.passages);
    expect(retried.map((p) => p.split(" ")[0])).toEqual(["p0", "p4", "p5", "p6", "p7", "p8", "p9"]);
  });
});

describe("changed documents", () => {
  it("A new plan version drops the translation", async () => {
    const world = await planWorld("One");
    await world.translate();
    await world.answer(0, { One: "Uno" });
    expect(world.blocks()).toContain("Uno");

    await world.setPlan("Two");

    expect(world.blocks()).toEqual(["Two"]);
    expect(world.notices()).toContain(CHANGED);
    expect(pressed(world)).toBe("false");
    expect(backend.requests).toHaveLength(1);
  });

  it("A change during the run stops it", async () => {
    const world = await planWorld(paragraphs(10, 2000));
    await world.translate();
    // With four requests at a time, the fifth starts as soon as the first is done.
    await world.answer(0, upper);
    expect(backend.requests).toHaveLength(5);

    await world.setPlan("Changed");

    const cancelled = backend.called("cancel_translation").map((c) => c.args.requestId);
    expect(cancelled.sort()).toEqual([1, 2, 3, 4].map((i) => world.sent(i).args.requestId).sort());
    for (let i = 1; i < 5; i += 1) await world.answer(i, upper);
    expect(backend.requests).toHaveLength(5);
    expect(world.blocks()).toEqual(["Changed"]);
    expect(world.notices()).toContain(CHANGED);
  });
});

describe("bounded work and cancel", () => {
  it("A long document goes in parts", async () => {
    const world = await planWorld(paragraphs(10, 2000));
    await world.translate();
    expect(backend.requests).toHaveLength(4);

    await world.answer(0, upper);
    await world.answer(1, upper);

    expect(world.notices()).toContain("Translating… 2 of 10");
    expect(backend.requests).toHaveLength(6);
    for (let i = 2; i < 10; i += 1) await world.answer(i, upper);
    expect(backend.requests.map((r) => r.args.passages.length)).toEqual(Array(10).fill(1));
    expect(world.notices()).toContain("AI translation (Spanish)");
  });

  it("A request holds at most 80 passages", async () => {
    const world = await planWorld(Array.from({ length: 81 }, (_, i) => `item ${i}`).join("\n\n"));

    await world.translate();

    expect(backend.requests.map((r) => r.args.passages.length)).toEqual([80, 1]);
  });

  it("A document that is too long is refused", async () => {
    for (const content of [paragraphs(49, 2000), paragraphs(1, 12_001)]) {
      const world = await planWorld(content);

      await world.translate();

      expect(world.notices()).toContain("This document is too long to translate.");
      expect(backend.called("translate_passages")).toEqual([]);
    }
  });

  it("Cancel stops the call", async () => {
    const world = await planWorld("Alpha");
    await world.translate();
    expect(world.blocks()).toContain("Alpha");
    const { requestId } = world.sent(0).args;
    const cancel = world.textButton("Cancel");
    await world.run(() => cancel?.focus());

    await world.click(cancel, "Cancel");

    expect(backend.called("cancel_translation").map((c) => c.args)).toEqual([{ requestId }]);
    expect(world.notices()).toBe("");
    expect(world.blocks()).toEqual(["Alpha"]);
    expect(document.activeElement).toBe(world.translateButton());

    await world.answer(0, { Alpha: "Alfa" });
    expect(world.blocks()).toEqual(["Alpha"]);
    expect(world.notices()).toBe("");
  });

  it("A press of translate during a run cancels it", async () => {
    const world = await planWorld("Alpha");
    await world.translate();

    await world.translate();

    expect(backend.called("cancel_translation")).toHaveLength(1);
    expect(backend.requests).toHaveLength(1);
    expect(world.notices()).toBe("");
  });
});
