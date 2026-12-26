// @vitest-environment happy-dom
import { cleanup } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/specTabsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));

import { bodyOf, reads, type Read } from "@/test/specTabsBackend";
import { change, createWorld, deferred, settle } from "@/test/specTabsWorld";

const LEAN_TABS = ["proposal", "specs", "plan", "tasks"];
const NOT_FOUND = "File not found";
const MOVED = "This change may have been moved or archived.";

// Reads of the named files stay pending until the test settles them.
function heldReads(...paths: string[]) {
  const held = new Map(paths.map((p) => [p, deferred<string>()]));
  return {
    read: (read: Read) => held.get(read.artifactPath)?.promise ?? bodyOf(read),
    async resolve(path: string) {
      held.get(path)!.resolve(bodyOf({ sessionId: "A", changeName: "lean", artifactPath: path }));
      await settle();
    },
    async reject(path: string) {
      held.get(path)!.reject("failed to read");
      await settle();
    },
  };
}

describe("active tab", () => {
  it("A change opens on its first tab", async () => {
    const world = createWorld({ list: () => [change("study", ["research", "proposal", "tasks"])] });

    await world.openChange("study");

    expect(world.isActive("Research")).toBe(true);
    expect(world.text("study", "research.md")).not.toBeNull();
  });

  it("The first tab is not remembered", async () => {
    let tabs = ["research", "proposal", "tasks"];
    const world = createWorld({ list: () => [change("study", tabs)] });
    await world.openChange("study");
    expect(world.isActive("Research")).toBe(true);

    await world.close("spec-study");
    tabs = ["proposal", "research", "tasks"];
    await world.openChange("study");

    expect(world.isActive("Proposal")).toBe(true);
    expect(world.text("study", "proposal.md")).not.toBeNull();
  });

  // Guard: passes today. It catches a derived tab that ignores the remembered one.
  it("Remembered tab is kept", async () => {
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])] });
    world.remember("lean", "plan");

    await world.openChange("lean");

    expect(world.isActive("Plan")).toBe(true);
    expect(world.text("lean", "plan.md")).not.toBeNull();
  });
});

describe("reads and missing changes", () => {
  it("Remembered tab that the change does not have", async () => {
    const held = heldReads("design.md");
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])], read: held.read });
    world.remember("lean", "design");

    await world.openChange("lean");
    expect(world.text("lean", "proposal.md")).not.toBeNull();
    if (reads.some((r) => r.artifactPath === "design.md")) await held.reject("design.md");

    expect(world.isActive("Proposal")).toBe(true);
    expect(world.text("lean", "proposal.md")).not.toBeNull();
    expect(world.panel().queryByText(NOT_FOUND)).toBeNull();
  });

  it("A late read of an earlier tab is ignored", async () => {
    const held = heldReads("proposal.md");
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])], read: held.read });
    await world.openChange("lean");

    await world.choose("Tasks");
    expect(world.text("lean", "tasks.md")).not.toBeNull();
    await held.reject("proposal.md");

    expect(world.text("lean", "tasks.md")).not.toBeNull();
    expect(world.panel().queryByText(NOT_FOUND)).toBeNull();
  });

  it("A late success of an earlier tab does not replace the text", async () => {
    const held = heldReads("proposal.md");
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])], read: held.read });
    await world.openChange("lean");

    await world.choose("Tasks");
    await held.resolve("proposal.md");

    expect(world.text("lean", "tasks.md")).not.toBeNull();
    expect(world.text("lean", "proposal.md")).toBeNull();
  });

  it("A change missing from the list ends the wait", async () => {
    for (const listFails of [false, true]) {
      // The first list feeds the change list the user clicks; the panel's own read comes after it.
      let gone = false;
      const world = createWorld({
        list: () => {
          if (!gone) return [change("gone", ["proposal", "tasks"])];
          if (listFails) return Promise.reject("list failed");
          return [change("other", ["proposal"])];
        },
        read: () => new Promise<string>(() => {}),
      });
      await settle();
      gone = true;

      await world.openChange("gone");

      expect(world.panel().queryByText(NOT_FOUND)).not.toBeNull();
      expect(world.panel().queryByText(MOVED)).not.toBeNull();
      expect(world.panel().queryByText("Loading...")).toBeNull();
      cleanup();
    }
  });
});

describe("single-spec panel and sessions", () => {
  it("A chosen spec wins over the remembered tab", async () => {
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])] });
    world.remember("lean", "plan");

    await world.openSpec("lean", "alpha");

    expect(world.isActive("Specs")).toBe(true);
    expect(world.text("lean", "specs/alpha/spec.md")).not.toBeNull();

    await world.openChange("lean");
    expect(world.isActive("Plan")).toBe(true);
  });

  it("A tab choice stays with the single-spec panel", async () => {
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])] });
    world.remember("lean", "plan");
    await world.openSpec("lean", "alpha");

    await world.choose("Tasks");
    await world.openChange("lean");
    expect(world.isActive("Plan")).toBe(true);
    await world.openSpec("lean", "alpha");
    expect(world.isActive("Tasks")).toBe(true);
    expect(world.text("lean", "tasks.md")).not.toBeNull();

    await world.close("spec-lean-alpha");
    await world.reopen();
    expect(world.isActive("Tasks")).toBe(true);
    expect(world.text("lean", "tasks.md")).not.toBeNull();

    await world.close("spec-lean-alpha");
    await world.openSpec("lean", "alpha");
    expect(world.isActive("Specs")).toBe(true);
    expect(world.text("lean", "specs/alpha/spec.md")).not.toBeNull();
  });

  it("A session switch shows the new session's panel", async () => {
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha"])] });
    await world.switchSession("B");
    await world.openSpec("lean", "alpha");
    await world.switchSession("A");
    await world.openSpec("lean", "alpha");
    await world.choose("Tasks");
    expect(world.text("lean", "tasks.md")).not.toBeNull();

    await world.switchSession("B");

    expect(world.text("lean", "specs/alpha/spec.md", "B")).not.toBeNull();
    expect(world.panel().queryByText("specs/alpha/spec.md")).toBeNull();
  });
});

describe("tab bar", () => {
  it("Change with only specs opens on the specs list", async () => {
    const world = createWorld({
      list: () => [change("only-specs", ["specs"], ["alpha"])],
      read: (read) => (read.artifactPath.startsWith("specs/") ? bodyOf(read) : Promise.reject("no such file")),
    });

    await world.openChange("only-specs");

    expect(world.panel().queryByText("specs/alpha/spec.md")).not.toBeNull();
    expect(world.queryTab("Specs")).toBeNull();
    expect(world.panel().queryByText(NOT_FOUND)).toBeNull();
  });

  it("Keyboard cycles in the displayed order", async () => {
    const world = createWorld({ list: () => [change("lean", LEAN_TABS, ["alpha", "beta"])] });

    await world.openChange("lean");

    expect(world.tabBar()).toEqual(["Proposal", expect.stringMatching(/^Specs\s*2$/), "Plan", "Tasks"]);
    await world.keys("{Shift>}{ArrowRight}{/Shift}");
    expect(world.isActive("Specs")).toBe(true);
    await world.keys("{Shift>}{ArrowLeft}{/Shift}");
    expect(world.isActive("Proposal")).toBe(true);
    await world.keys("{Shift>}{ArrowLeft}{/Shift}");
    expect(world.isActive("Tasks")).toBe(true);
  });
});
