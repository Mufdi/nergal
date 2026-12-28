// @vitest-environment happy-dom
import { createWorld } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { describe, expect, it } from "vitest";

describe("annotations on a translated spec", () => {
  it("A translated spec cannot be annotated", async () => {
    const world = await createWorld();
    backend.artifacts.set("one/proposal.md", "Proposal one");
    await world.openSpec("one");
    await world.translate();
    await world.answer(0, { "Proposal one": "Propuesta uno" });
    await world.translate();
    await world.ctrlShiftH();
    expect(world.annotating()).toBe(true);

    await world.translate();
    expect(world.blocks()).toContain("Propuesta uno");
    expect(world.annotating()).toBe(false);
    await world.ctrlShiftH();

    expect(world.annotating()).toBe(false);
    expect(world.blocks()).toContain("Propuesta uno");
    expect(world.iconButton("highlighter")?.disabled).toBe(true);
    expect(backend.requests).toHaveLength(1);
  });
});
