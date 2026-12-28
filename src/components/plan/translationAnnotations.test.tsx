// @vitest-environment happy-dom
import { createWorld, type World } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { activeAnnotationsAtom } from "@/stores/annotations";
import { appStore } from "@/stores/jotaiStore";
import { describe, expect, it } from "vitest";

const READY = "Translation ready. Press translate to show it.";
const CHANGED = "The document changed. Showing the original.";
const ES: Record<string, string> = {
  "Run the tests.": "Ejecuta las pruebas.",
  "Ship it.": "Publica.",
  One: "Uno",
};

const annotationCount = () => appStore.get(activeAnnotationsAtom).length;

const storedAnnotation = () => [
  { id: "a1", ann_type: "comment", target: "Run the tests.", content: "Why?", start_meta: "{}", end_meta: "{}" },
];

async function reviewedPlan(content = "Run the tests.") {
  const world = await createWorld();
  backend.annotations = storedAnnotation();
  await world.openPlan(content, { review: true });
  expect(annotationCount()).toBe(1);
  return world;
}

async function translateAndAnswer(world: World) {
  const index = backend.requests.length;
  await world.translate();
  await world.answer(index, ES);
}

const markedText = (world: World) =>
  world
    .visible("mark[data-highlight-id]")
    .map((mark) => mark.textContent)
    .join("");

describe("annotations and translation", () => {
  it("Translating leaves annotation mode", async () => {
    const world = await reviewedPlan();
    await translateAndAnswer(world);
    await world.translate();
    await world.ctrlShiftH();
    expect(world.annotating()).toBe(true);

    await world.translate();
    expect(world.blocks()).toContain("Ejecuta las pruebas.");
    await world.ctrlShiftH();

    expect(world.annotating()).toBe(false);
    expect(annotationCount()).toBe(1);
    expect(world.iconButton("highlighter")?.disabled).toBe(true);

    await world.translate();
    expect(markedText(world)).toBe("Run the tests.");
  });

  it("A run that ends during an annotation waits", async () => {
    const views: [string, (world: World) => Promise<void>][] = [
      ["plan", (world) => world.openPlan("Run the tests.", { review: true })],
      [
        "spec",
        async (world) => {
          backend.artifacts.set("one/proposal.md", "Run the tests.");
          await world.openSpec("one");
        },
      ],
    ];
    for (const [view, open] of views) {
      const world = await createWorld();
      await open(world);
      await world.translate();
      await world.ctrlShiftH();
      expect(world.annotating(), view).toBe(true);
      const input = await world.typeNote("my note");

      await world.answer(0, ES);

      expect(world.blocks(), view).toContain("Run the tests.");
      expect(world.blocks(), view).not.toContain("Ejecuta las pruebas.");
      expect(input.isConnected, view).toBe(true);
      expect(input.value, view).toBe("my note");
      expect(document.activeElement, view).toBe(input);
      expect(world.notices(), view).toContain(READY);

      await world.leaderJ();

      expect(world.blocks(), view).toContain("Ejecuta las pruebas.");
      expect(world.toolbar(), view).toBeNull();
      expect(world.annotating(), view).toBe(false);
      expect(document.activeElement, view).toBe(world.translateButton());
      expect(backend.requests, view).toHaveLength(1);

      await world.keyDown({ key: "1", code: "Digit1" });
      await world.keyDown({ key: "Enter", code: "Enter" });
      await world.keyDown({ key: "ArrowDown", code: "ArrowDown" });
      expect(world.toolbar(), view).toBeNull();
      expect(annotationCount(), view).toBe(0);
    }
  });

  it("The plan can be answered from the translation", async () => {
    const decisions = () => backend.called("submit_plan_decision").map((c) => c.args);

    const original = await reviewedPlan();
    await original.click(original.textButton("Revise"), "Revise");
    const fromOriginal = decisions()[0];
    expect(fromOriginal.feedback).toContain("Why?");

    const translated = await reviewedPlan();
    await translateAndAnswer(translated);
    expect(translated.blocks()).toContain("Ejecuta las pruebas.");
    await translated.click(translated.textButton("Revise"), "Revise");
    expect(decisions()).toEqual([fromOriginal]);

    const other = await createWorld();
    await other.openPlan("Ship it.", { review: true });
    await translateAndAnswer(other);
    expect(other.blocks()).toContain("Publica.");
    await other.click(other.textButton("Approve"), "Approve");
    expect(decisions()).toEqual([{ sessionId: "claude-1", decisionPath: "/decisions/1", approved: true }]);
  });

  it("A waiting translation is dropped when the plan changes", async () => {
    async function reachReady() {
      const world = await createWorld();
      await world.openPlan("One", { review: true });
      await world.translate();
      await world.ctrlShiftH();
      await world.answer(0, ES);
      expect(world.notices()).toContain(READY);
      expect(world.blocks()).toContain("One");
      return world;
    }

    const kept = await reachReady();
    backend.language = "French";
    await kept.translate();
    expect(kept.blocks()).toContain("Uno");
    expect(kept.notices()).toContain("AI translation (Spanish)");
    expect(backend.requests).toHaveLength(1);

    const dropped = await reachReady();
    await dropped.setPlan("Two");
    expect(dropped.blocks()).toContain("Two");
    expect(dropped.notices()).toContain(CHANGED);
    expect(backend.requests).toHaveLength(1);
  });

  it("Annotating one document does not hold back another", async () => {
    const world = await createWorld();
    await world.openPlan("Run the tests.", { review: true });
    await world.ctrlShiftH();
    expect(world.annotating()).toBe(true);
    backend.notes.set("A.md", "Ship it.");
    await world.openNote("A.md");
    expect(world.annotating()).toBe(true);

    await translateAndAnswer(world);

    expect(world.blocks()).toContain("Publica.");
    expect(world.notices()).not.toContain(READY);
  });
});
