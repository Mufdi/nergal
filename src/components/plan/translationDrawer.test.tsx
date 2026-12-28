// @vitest-environment happy-dom
import { createWorld, isVisible, settle } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { afterEach, describe, expect, it, vi } from "vitest";

afterEach(() => vi.restoreAllMocks());

describe("annotation list beside a translation", () => {
  it("The annotation list leads back to the original", async () => {
    const world = await createWorld();
    backend.annotations = [
      { id: "a1", ann_type: "comment", target: "Run the tests.", content: "Why?", start_meta: "{}", end_meta: "{}" },
    ];
    await world.openPlan("Run the tests.", { review: true });
    await world.translate();
    await world.answer(0, { "Run the tests.": "Ejecuta las pruebas." });
    expect(world.blocks()).toContain("Ejecuta las pruebas.");
    // The list sits outside the panel card.
    const chip = Array.from(document.querySelectorAll("button")).find((b) => b.textContent === "1 annotation");
    await world.click(chip ?? null, "annotation list");
    // Recorded at the moment of the call: a hidden mark cannot be scrolled to.
    const scrolled: { text: string | null; visible: boolean }[] = [];
    vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(function (this: HTMLElement) {
      if (this.matches("mark[data-highlight-id]")) scrolled.push({ text: this.textContent, visible: isVisible(this) });
    });

    await world.click(document.querySelector<HTMLElement>("[data-annotations-drawer] [data-nav-item]"), "annotation in the list");
    await settle();

    expect(world.blocks()).toContain("Run the tests.");
    expect(world.blocks()).not.toContain("Ejecuta las pruebas.");
    expect(world.notices()).not.toContain("AI translation");
    expect(scrolled).toContainEqual({ text: "Run the tests.", visible: true });
    expect(backend.requests).toHaveLength(1);
  });
});
