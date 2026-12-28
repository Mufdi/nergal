// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, type LaunchOptions, type SpecArtifactWorld } from "@/test/specArtifactWorld";

let world: SpecArtifactWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

/// The tab of the change `demo`, on the tab `label` or on its first one.
async function open(files: Record<string, string>, label?: string, options?: LaunchOptions) {
  world = await launch(files, options);
  await world.openChange("demo");
  if (label) await world.choose(label);
  return world;
}

describe("Default read-only mode", () => {
  it("Spec opens in read-only", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/specs/alpha/spec.md": "# Alpha" });
    const readOnly = () => [w.hasEditor(), w.annotating(), w.panel().querySelector("[data-annotatable]") !== null];
    expect(w.heading()).toBe("Why");
    expect(readOnly()).toEqual([false, false, false]);

    await w.choose("Specs");
    await w.press(/alpha/);
    await w.tick(50);

    expect(w.heading()).toBe("Alpha");
    expect(readOnly()).toEqual([false, false, false]);
  });
});

describe("Outside changes of an open artifact", () => {
  it("The agent writes an artifact without unsaved text", async () => {
    const w = await open({ "demo/tasks.md": "- [ ] one" });
    const ticked = () => w.reading()!.querySelector<HTMLInputElement>("input[type='checkbox']")!.checked;
    expect(ticked()).toBe(false);

    w.outside("demo/tasks.md", "- [x] one");
    await w.tick(2100);
    expect(ticked()).toBe(true);

    w.outside("demo/tasks.md", "- [ ] one");
    await w.tick(2100);
    await w.edit();
    w.outside("demo/tasks.md", "- [x] one");
    await w.tick(2100);
    expect(w.text()).toBe("- [x] one");
    expect(w.saves).toEqual([]);
  });

  it("A missing artifact shows as not found until it returns", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });
    expect(w.heading()).toBe("Plan");

    w.remove("demo/plan.md");
    await w.tick(2100);
    expect(w.screen()).toContain("File not found");
    expect(w.screen()).toContain("This change may have been moved or archived.");

    w.outside("demo/plan.md", "back");
    await w.tick(2100);
    expect(w.screen()).not.toContain("File not found");
    expect(w.reading()?.textContent).toContain("back");
  });

  it("A first read that fails shows as not found", async () => {
    world = await launch({ "demo/plan.md": "# Plan" });
    const held = world.hold("read_openspec_artifact");
    await world.openChange("demo");
    await world.run(() => held.release("permission denied"));
    await world.tick(50);

    expect(world.screen()).toContain("File not found");
    expect(world.hasEditor()).toBe(false);
  });
});
