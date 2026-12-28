// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { launch, type SpecArtifactWorld } from "@/test/specArtifactWorld";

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

const DELETED = "This file was deleted. Autosave is paused.";
const PLAN = "openspec/changes/demo/plan.md";
const ARCHIVE = "2026-01-02-demo";
const TWO = { sessions: ["A", "B"] };

async function editing(file: string, files: Record<string, string>) {
  world = await launch(files, TWO);
  await world.openChange("demo");
  if (file !== "proposal.md") await world.choose("Plan");
  await world.edit();
  return world;
}

async function toSessionBAndBack(w: SpecArtifactWorld) {
  await w.switchSession("B");
  await w.switchSession("A");
  await w.openChange("demo");
}

async function toAnotherTabAndBack(w: SpecArtifactWorld) {
  await w.openChange("other");
  await w.openChange("demo");
}

function expectChoice(w: SpecArtifactWorld) {
  expect(w.screen()).not.toContain("File not found");
  expect(w.text()).toBe("old mine");
  expect(w.screen()).toContain(DELETED);
  expect(w.hasButton("Keep mine")).toBe(true);
  expect(w.hasButton("Discard file")).toBe(true);
}

describe("Held text after leaving the panel", () => {
  it("Coming back to an artifact of an archived change", async () => {
    const w = await editing("proposal.md", { "demo/proposal.md": "old" });
    await w.type(" mine");
    w.archive("demo", ARCHIVE);
    await w.tick(1000);
    expectChoice(w);

    await toSessionBAndBack(w);

    expectChoice(w);
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.screen()).toContain("Not saved:");
    expect(w.text()).toBe("old mine");
    expect(w.read("demo/proposal.md")).toBeNull();
    expect(w.read(`archive/${ARCHIVE}/proposal.md`)).toBe("old");

    await w.press("Discard file");
    await w.tick(2100);
    expect(w.screen()).toContain("File not found");
    expect(w.hasEditor()).toBe(false);
    expect(w.read("demo/proposal.md")).toBeNull();
    expect(w.read(`archive/${ARCHIVE}/proposal.md`)).toBe("old");
  });

  it("Coming back to an archived change with no unsaved text shows it as not found", async () => {
    world = await launch({ "demo/proposal.md": "old" }, TWO);
    await world.openChange("demo");
    await world.edit();
    world.archive("demo", ARCHIVE);
    await world.tick(2100);

    await toSessionBAndBack(world);

    expect(world.screen()).toContain("File not found");
    expect(world.hasEditor()).toBe(false);
    expect(world.saves).toEqual([]);
  });

  it.each([
    ["another panel tab", toAnotherTabAndBack],
    ["another session", toSessionBAndBack],
  ])("Coming back to a deleted artifact, from %s", async (_from, leaveAndReturn) => {
    const w = await editing("plan.md", {
      "demo/proposal.md": "# Why",
      "demo/plan.md": "old",
      "other/proposal.md": "# Other",
    });
    await w.type(" mine");
    w.remove("demo/plan.md");
    await w.tick(1000);
    expectChoice(w);

    await leaveAndReturn(w);

    expect(w.hasButton(/^Plan/)).toBe(true);
    await w.choose("Plan");
    expectChoice(w);
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.read("demo/plan.md")).toBe("old mine");
  });
});

/// `plan.md` under edit, with the app mounted so that the window can be closed.
async function editingBeforeExit() {
  world = await launch({ "demo/plan.md": "old" }, TWO);
  await world.mountApp();
  await world.openChange("demo");
  await world.edit();
  return world;
}

async function startExit(w: SpecArtifactWorld) {
  const exit = { prevented: false, destroyed: false };
  fake.onDestroy = () => {
    exit.destroyed = true;
  };
  await w.run(
    () =>
      void fake.closeHandler!({
        preventDefault: () => {
          exit.prevented = true;
        },
      }),
  );
  return exit;
}

async function expectOneCopy(w: SpecArtifactWorld, exit: { prevented: boolean; destroyed: boolean }, text: string) {
  await w.tick(10_000);
  expect(exit).toEqual({ prevented: true, destroyed: true });
  expect(w.copies.map((c) => [c.sessionId, c.path, c.content])).toEqual([["A", PLAN, text]]);
  expect(w.called("write_recovery_copy")).toHaveLength(1);
}

describe("One copy when an exit starts during a delete", () => {
  it("while the copy of the deleted session is being written", async () => {
    const w = await editingBeforeExit();
    await w.replace("mine");
    w.outside("demo/plan.md", "agent");
    await w.tick(1000);
    const copy = w.hold("write_recovery_copy");
    await w.deleteSession("A");
    expect(copy.started).toBe(true);

    const exit = await startExit(w);
    await w.run(() => copy.release());

    await expectOneCopy(w, exit, "mine");
  });

  it("while the delete waits for a stuck save", async () => {
    const w = await editingBeforeExit();
    const save = w.hold("write_openspec_artifact");
    await w.replace("mine");
    const { deleteSessionWithGraceAction, DELETE_FINALIZES_IN_MS } = await import("@/stores/pendingDeletes");
    const [a] = w.appStore.get(w.workspace.workspacesAtom)[0].sessions;
    await w.run(() => w.appStore.set(deleteSessionWithGraceAction, a));
    // Inside the 2 s that the delete, once final, waits for the save.
    await w.tick(DELETE_FINALIZES_IN_MS + 500);
    expect(save.started).toBe(true);
    expect(w.called("write_recovery_copy")).toHaveLength(0);

    const exit = await startExit(w);

    await expectOneCopy(w, exit, "mine");
  });
});
