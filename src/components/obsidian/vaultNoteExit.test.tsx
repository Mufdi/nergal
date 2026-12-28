// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

// The first import of the app tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
  await import("@/App");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

async function editing(text: string, { app = false } = {}) {
  world = await launch({ "Plan.md": text });
  if (app) await world.mountApp();
  await world.openNote("Plan.md");
  await world.edit();
  return world;
}

describe("Unsaved text of a vault note survives every way out", () => {
  it("Leaving a note saves it", async () => {
    const w = await editing("one");
    await w.type("!");
    await w.tick(100);
    await w.closeTab("Plan.md");
    await w.tick(50);

    expect(w.read("Plan.md")).toBe("one!");
  });

  it("Closing a note with a conflict keeps its text", async () => {
    const w = await editing("old");
    await w.replace("mine");
    w.outside("Plan.md", "theirs");
    await w.closeTab("Plan.md");
    await w.tick(1000);

    expect(w.liveToast("Plan changed on disk")).not.toBeNull();
    await w.tick(30_000);
    expect(w.liveToast("Plan changed on disk")?.duration).toBeNull();

    await w.openNote("Plan.md");

    expect(w.liveToast("Plan changed on disk")).toBeNull();
    expect(w.hasEditor() ? w.text() : w.shown().trim()).toBe("mine");
    expect(w.hasButton("Keep mine")).toBe(true);
    expect(w.hasButton("Load disk version")).toBe(true);
    expect(w.read("Plan.md")).toBe("theirs");
    expect(w.writes).toEqual([]);
  });

  it("Quitting right after an edit of a note", async () => {
    const w = await editing("one", { app: true });
    await w.type("!");
    await w.tick(100);
    const ended = await w.quit();

    expect(ended.files.get(w.abs("Plan.md"))).toBe("one!");
    expect(ended.copies).toEqual([]);
  });

  it("Quitting with a conflict in a note", async () => {
    const w = await editing("old", { app: true });
    await w.replace("mine");
    w.outside("Plan.md", "theirs");
    await w.tick(1000);
    const ended = await w.quit();

    expect(ended.files.get(w.abs("Plan.md"))).toBe("theirs");
    expect(ended.copies.map((copy) => [copy.path, copy.content])).toEqual([[w.abs("Plan.md"), "mine"]]);
  });
});
