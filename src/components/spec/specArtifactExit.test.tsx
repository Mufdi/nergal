// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, type LaunchOptions, type SpecArtifactWorld } from "@/test/specArtifactWorld";

let world: SpecArtifactWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
  await import("@/App");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

const PLAN = "openspec/changes/demo/plan.md";
const TWO = { sessions: ["A", "B"] };

async function editingPlan(text: string, { app = false, ...options }: LaunchOptions & { app?: boolean } = {}) {
  world = await launch({ "demo/plan.md": text }, options);
  if (app) await world.mountApp();
  await world.openChange("demo");
  await world.edit();
  return world;
}

async function inConflict(options?: LaunchOptions & { app?: boolean }) {
  const w = await editingPlan("old", options);
  await w.replace("mine");
  w.outside("demo/plan.md", "agent");
  await w.tick(1000);
  return w;
}

describe("Unsaved text of an artifact survives every way out", () => {
  it("Switching sessions saves the artifact", async () => {
    world = await launch({ "demo/proposal.md": "# Why" }, TWO);
    const w = world;
    w.outside("demo/proposal.md", "# Of B", "B");
    await w.switchSession("B");
    await w.openChange("demo");
    await w.switchSession("A");
    await w.openChange("demo");
    await w.edit();
    await w.type("!");
    await w.tick(50);

    await w.switchSession("B");

    expect(w.read("demo/proposal.md")).toBe("# Why!");
    expect(w.read("demo/proposal.md", "B")).toBe("# Of B");
    expect(w.heading()).toBe("Of B");
    expect(w.hasEditor()).toBe(false);
  });

  it("Deleting a session with a conflict in an artifact", async () => {
    const w = await inConflict(TWO);

    await w.deleteSession("A");

    expect(w.copies.map((c) => [c.sessionId, c.path, c.content])).toEqual([["A", PLAN, "mine"]]);
    expect(w.toasts().join("\n")).toContain("Unsaved text recovered");
    expect(w.read("demo/plan.md")).toBe("agent");
  });

  it("Cleaning up a merged session saves first", async () => {
    const w = await editingPlan("plan");
    await w.type("!");
    await w.tick(50);

    await w.cleanupMerged("A");

    expect(w.cleanups.map((c) => c.files.get(w.keyOf("demo/plan.md")))).toEqual(["plan!"]);
  });

  it("Quitting with a conflict in an artifact", async () => {
    const w = await inConflict({ app: true });

    const ended = await w.quit();

    expect(ended.files.get(w.keyOf("demo/plan.md"))).toBe("agent");
    expect(ended.copies.map((c) => [c.sessionId, c.path, c.content])).toEqual([["A", PLAN, "mine"]]);
  });
});
