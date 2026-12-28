// @vitest-environment happy-dom
import { afterEach, beforeAll, expect, it } from "vitest";
import { launch } from "@/test/vaultNoteWorld";

let world: Awaited<ReturnType<typeof launch>> | null = null;

beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

const content = () => document.querySelector<HTMLElement>("[data-saved-doc] .cm-content")!;

it("An editor off screen takes no text", async () => {
  world = await launch({ "Plan.md": "old" });
  await world.openNote("Plan.md");
  await world.edit();
  expect(content().contentEditable).toBe("true");

  await world.edit();
  expect(content().contentEditable).toBe("false");
  await world.edit();
  expect(content().contentEditable).toBe("true");

  await world.run(() => world!.view().focus());
  world.remove("Plan.md");
  await world.tick(2100);
  expect(world.screen()).toContain("This note no longer exists.");
  expect(content().contentEditable).toBe("false");
});
