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

const CHANGED = "This file changed on disk. Autosave is paused.";
const DELETED = "This file was deleted. Autosave is paused.";

async function editing(file: string, text: string) {
  const w = await open({ [`demo/${file}`]: text });
  await w.edit();
  return w;
}

describe("Editing an artifact of an active change", () => {
  it("An artifact opens in the editor and saves", async () => {
    const w = await open({ "demo/proposal.md": "# Why" });
    await w.focusPanel();

    await w.leaderShiftM();
    expect(w.text()).toBe("# Why");
    expect(w.editorFocused()).toBe(true);
    await w.type("!");
    await w.tick(1000);
    expect(w.read("demo/proposal.md")).toBe("# Why!");
    expect(w.saves).toEqual([
      { sessionId: "A", changeName: "demo", artifactPath: "proposal.md", content: "# Why!", expected: "# Why" },
    ]);

    await w.leaderShiftM();
    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("Why!");
  });

  it("Another artifact opens in the reading view", async () => {
    const w = await open({ "demo/proposal.md": "a", "demo/tasks.md": "# Tasks" });
    await w.edit();
    await w.type("!");
    await w.tick(50);

    await w.choose("Tasks");
    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("Tasks");
    expect(w.read("demo/proposal.md")).toBe("a!");

    await w.choose("Proposal");
    expect(w.text()).toBe("a!");
  });

  it("Navigation keys act on the text in the editor", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/specs/alpha/spec.md": "abc" }, "Specs");
    await w.press(/alpha/);
    await w.tick(50);
    await w.edit();
    await w.run(() => w.view().focus());
    await w.run(() => w.view().dispatch({ selection: { anchor: 3 } }));

    await w.keyDown({ key: "Backspace", code: "Backspace" });
    await w.keyDown({ key: "ArrowLeft", code: "ArrowLeft", shiftKey: true });
    await w.tick(50);

    expect(w.text()).toBe("ab");
    expect(w.selected()).toBe("b");
    expect(w.screen()).toContain("All specs");
    expect(w.screen()).not.toContain("specs/alpha/spec.md");
  });
});

const CONSOLIDATED = "Consolidated specs are read-only.";
const ARCHIVED = "Archived changes are read-only.";
const MIXED = "This file mixes line endings. Edit it in another editor.";

async function refusesTheEditor(w: SpecArtifactWorld, reason: string) {
  expect(w.editDisabled()).toBe(true);
  expect(w.button("Edit").getAttribute("aria-description")).toBe(reason);
  await w.focusPanel();
  await w.leaderShiftM();
  expect(w.hasEditor()).toBe(false);
  expect(w.toasts().join("\n")).toContain(reason);
  expect(w.saves).toEqual([]);
}

describe("What can be edited in the spec panel", () => {
  it("Consolidated and archived artifacts are read-only", async () => {
    world = await launch({ "_master/specs/cap/spec.md": "# Cap" });
    await world.openChange("_master", "specs/cap/spec.md");
    expect(world.heading()).toBe("Cap");
    await refusesTheEditor(world, CONSOLIDATED);
    world.dispose();
    (await import("@testing-library/react")).cleanup();

    world = await launch({ "archive/2026-01-01-old/proposal.md": "# Old" });
    await world.openChange("2026-01-01-old");
    expect(world.heading()).toBe("Old");
    await refusesTheEditor(world, ARCHIVED);
  });

  it("An artifact with mixed line endings is read-only", async () => {
    const w = await open({ "demo/design.md": "a\r\nb\nc" });
    await refusesTheEditor(w, MIXED);
  });
});

describe("Unsaved text against the file", () => {
  it("The agent writes an artifact with unsaved text", async () => {
    const w = await editing("plan.md", "old");
    await w.replace("mine");
    w.outside("demo/plan.md", "agent");
    await w.tick(2100);

    expect(w.screen()).toContain(CHANGED);
    expect(w.hasButton("Load disk version")).toBe(true);
    expect(w.read("demo/plan.md")).toBe("agent");
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.read("demo/plan.md")).toBe("mine");

    await w.replace("mine again");
    w.outside("demo/plan.md", "agent");
    await w.tick(2100);
    const writes = w.writes.length;
    await w.press("Load disk version");
    await w.tick(3000);

    expect(w.text()).toBe("agent");
    expect(w.read("demo/plan.md")).toBe("agent");
    expect(w.writes).toHaveLength(writes);
  });

  it("A change is archived during an edit", async () => {
    const archived = "archive/2026-01-02-demo/proposal.md";
    const afterTheMove = async (w: SpecArtifactWorld) => {
      expect(w.screen()).toContain(DELETED);
      expect(w.read(archived)).toBe("old");
      await w.press("Keep mine");
      await w.tick(1000);
      expect(w.screen()).toContain("Not saved:");
      expect(w.read("demo/proposal.md")).toBeNull();
      expect(w.read(archived)).toBe("old");
      expect(w.text()).toBe("mine");
    };

    const saveFirst = await editing("proposal.md", "old");
    await saveFirst.replace("mine");
    // A held read keeps the poll from seeing the move first.
    saveFirst.hold("read_openspec_artifact");
    saveFirst.archive("demo", "2026-01-02-demo");
    await saveFirst.tick(400);
    expect(saveFirst.saves).toHaveLength(1);
    await afterTheMove(saveFirst);
    saveFirst.dispose();
    (await import("@testing-library/react")).cleanup();

    world = await launch({ "demo/proposal.md": "old" });
    const attached = Date.now();
    await world.openChange("demo");
    await world.edit();
    // The poll runs every 2 s from the attach: the edit lands 100 ms before one.
    await world.tick(1900 - ((Date.now() - attached) % 2000) + 2000);
    await world.replace("mine");
    world.archive("demo", "2026-01-02-demo");
    await world.tick(150);
    expect(world.saves).toEqual([]);
    await world.tick(1000);
    await afterTheMove(world);
  });
});
