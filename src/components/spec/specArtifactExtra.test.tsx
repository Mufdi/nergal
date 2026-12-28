// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { dismissToast, fakeToast } from "@/test/fakeToast";
import { launch, type SpecArtifactWorld } from "@/test/specArtifactWorld";

let world: SpecArtifactWorld | null = null;

beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

async function open(files: Record<string, string>, label: string, sessions?: string[]) {
  world = await launch(files, { sessions });
  await world.openChange("demo");
  await world.choose(label);
  return world;
}

describe("A failed first read", () => {
  it("shows File not found, refuses the editor and shows the file once it can be read", async () => {
    world = await launch({ "demo/proposal.md": "# Why" });
    const read = fake.handlers.get("read_openspec_artifact")!;
    fake.handlers.set("read_openspec_artifact", () => {
      throw new Error("permission denied");
    });
    await world.openChange("demo");

    expect(world.screen()).toContain("File not found");
    await world.edit();
    expect(world.hasEditor()).toBe(false);
    expect(world.button("Edit").getAttribute("aria-description")).toBe("This file could not be read.");

    fake.handlers.set("read_openspec_artifact", read);
    await world.tick(2100);
    expect(world.heading()).toBe("Why");
  });
});

describe("A read that was running when annotation mode started", () => {
  it("does not replace the shown text", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/plan.md": "# One" }, "Plan");
    const held = w.hold("read_openspec_artifact");
    w.outside("demo/plan.md", "# Two");
    await w.tick(2100);
    await w.annotate();
    await w.run(() => held.release());

    expect(w.panel().querySelector("h1")?.textContent).toBe("One");
  });
});

describe("A conflict of an artifact that no view shows", () => {
  it("names the change and the file, and goes away with its session", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/plan.md": "one" }, "Plan", ["A", "B"]);
    await w.edit();
    await w.type(" mine");
    w.outside("demo/plan.md", "theirs");
    await w.tick(2100);
    await w.switchSession("B");

    const message = () => fakeToast.live.find((toast) => toast.message === "demo/plan.md changed on disk");
    expect(message()?.description).toBe("Autosave is paused. Open the file to choose a version.");
    const id = message()!.id;

    await w.deleteSession("A");

    expect(fakeToast.dismissed).toContain(id);
    expect(w.copies.map((copy) => [copy.sessionId, copy.path, copy.content])).toEqual([
      ["A", "openspec/changes/demo/plan.md", "one mine"],
    ]);
    dismissToast(id);
  });
});

describe("A session that goes while the app quits", () => {
  it("keeps one recovery copy of the artifact", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/plan.md": "one" }, "Plan");
    await w.edit();
    await w.type(" mine");
    w.outside("demo/plan.md", "theirs");
    await w.tick(2100);
    const work = await import("@/lib/fileWork");

    await w.run(() => {
      void work.flushFilesForExit();
      void work.copyFilesBeforePrune(["A"]);
    });
    await w.tick(3000);

    expect(w.copies.map((copy) => copy.content)).toEqual(["one mine"]);
  });
});
