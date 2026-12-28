// @vitest-environment happy-dom
import { createWorld } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { describe, expect, it } from "vitest";
import { acceptAnswer } from "./translation";

async function translatedPlan(content: string, answers: (passage: string) => string) {
  const world = await createWorld();
  await world.openPlan(content);
  await world.translate();
  await world.answer(0, answers);
  return world;
}

describe("review fixes of the passages", () => {
  it("A link without text does not block the document", async () => {
    for (const heading of ["## [](#install)Install", "## [ ](#install)Install"]) {
      const world = await translatedPlan(heading, () => "⟦1⟧Instalar");

      expect(world.visible("h2").map((h) => h.textContent?.trim()), heading).toEqual(["Instalar"]);
      expect(
        world.visible("h2 a").map((a) => a.getAttribute("href")),
        heading,
      ).toEqual(["#install"]);
      expect(world.notices(), heading).toContain("AI translation (Spanish)");
    }
  });

  it("An answer with only marks is rejected", () => {
    const passage = "Do not run ⟦1⟧ on production";
    expect(acceptAnswer(passage, "No ejecutes ⟦1⟧ en producción")).toBe(true);

    expect(["⟦1⟧", " ⟦1⟧ . "].filter((answer) => acceptAnswer(passage, answer))).toEqual([]);
  });

  it("Two rules are not frontmatter", async () => {
    const spanish: Record<string, string> = { "First part.": "Primera parte.", "Second part.": "Segunda parte." };

    const world = await translatedPlan("---\n\nFirst part.\n---\nSecond part.", (passage) => spanish[passage]);

    expect(backend.requests.flatMap((r) => r.args.passages)).toEqual(["First part.", "Second part."]);
    expect(world.blocks()).toEqual(["Primera parte.", "Segunda parte."]);
  });
});
