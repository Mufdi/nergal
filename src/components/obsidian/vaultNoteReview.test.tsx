// @vitest-environment happy-dom
import { afterEach, beforeAll, expect, it } from "vitest";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

// The first import of the app tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

it("Closing a note after its choice showed keeps the message", async () => {
  const w = (world = await launch({ "Plan.md": "old" }));
  await w.openNote("Plan.md");
  await w.edit();
  await w.replace("mine");
  w.outside("Plan.md", "theirs");
  await w.tick(5000);
  expect(w.hasButton("Keep mine")).toBe(true);
  expect(w.liveToast("Plan changed on disk")).toBeNull();

  await w.closeTab("Plan.md");
  await w.tick(50);

  expect(w.liveToast("Plan changed on disk")?.duration).toBeNull();
  expect(w.read("Plan.md")).toBe("theirs");
});
