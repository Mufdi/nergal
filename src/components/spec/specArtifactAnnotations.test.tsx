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

const SEND_OR_CLEAR = "Send or clear the annotations to edit.";
const RETURN_TO_READ = "Return to the reading view to annotate.";
const FILES = { "demo/proposal.md": "# Why", "demo/plan.md": "# Plan", "demo/tasks.md": "# Tasks" };

describe("Editing and annotating exclude each other", () => {
  it("Unsent annotations block the editor", async () => {
    world = await launch(FILES);
    const w = world;
    w.stored("demo/plan.md");
    await w.openChange("demo");
    await w.choose("Plan");
    await w.focusPanel();

    await w.leaderShiftM();

    expect(w.hasEditor()).toBe(false);
    expect(w.toasts().join("\n")).toContain(SEND_OR_CLEAR);
    expect(w.editDisabled()).toBe(true);
    expect(w.tabText("Plan")).toBe("Plan1");

    await w.annotate();
    await w.pressIcon("trash2");
    expect(w.annotating()).toBe(true);
    await w.focusPanel();
    await w.leaderShiftM();
    expect(w.text()).toBe("# Plan");
    expect(w.annotating()).toBe(false);
  });

  it("An annotation of an agent does not close the editor", async () => {
    for (const back of ["key", "button"] as const) {
      const w = await open(FILES);
      await w.edit();
      await w.annotatedByAgent("demo/proposal.md");
      await w.choose("Tasks");
      await w.choose("Proposal");
      expect(w.text(), back).toBe("# Why");

      if (back === "key") {
        await w.run(() => w.view().focus());
        await w.leaderShiftM();
      } else {
        await w.edit();
      }
      expect(w.hasEditor(), back).toBe(false);
      expect(w.editDisabled(), back).toBe(true);

      await w.annotate();
      await w.pressIcon("trash2");
      await w.annotate();
      expect(w.editDisabled(), back).toBe(false);
      expect(w.hasEditor(), back).toBe(false);
      w.dispose();
      (await import("@testing-library/react")).cleanup();
    }
  });

  it("The editor blocks annotation mode", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });
    await w.edit();
    await w.run(() => w.view().focus());

    await w.toggleAnnotationKey();
    expect(w.text()).toBe("# Plan");
    expect(w.annotating()).toBe(false);
    expect(w.toasts().join("\n")).toContain(RETURN_TO_READ);

    await w.annotate();
    expect(w.text()).toBe("# Plan");
    expect(w.annotating()).toBe(false);
  });

  it("The text stays still during annotation mode", async () => {
    const w = await open({ "demo/plan.md": "old" });
    await w.annotate();
    expect(w.annotating()).toBe(true);

    w.outside("demo/plan.md", "new");
    await w.tick(5000);
    expect(w.screen()).toContain("old");
    expect(w.screen()).not.toContain("new");

    await w.annotate();
    await w.tick(2100);
    expect(w.reading()?.textContent).toContain("new");
  });
});

describe("Annotation mode as before", () => {
  it("Toggle into annotation mode via button", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });

    await w.annotate();

    expect(w.annotating()).toBe(true);
    expect(w.panel().querySelector("[data-annotatable]")).not.toBeNull();
    const button = w.annotateButton()!;
    expect(button.textContent === "Annotate" || button.getAttribute("aria-pressed") === "true").toBe(true);
  });

  it("Toggle into annotation mode via shortcut", async () => {
    const w = await open({ "demo/proposal.md": "# Why", "demo/plan.md": "# Plan" }, "Plan");
    await w.focusPanel();
    const tabs = w.appStore.get(w.rightPanel.activeTabsAtom);

    await w.toggleAnnotationKey();

    expect(w.annotating()).toBe(true);
    expect(w.appStore.get(w.rightPanel.activeTabsAtom)).toBe(tabs);
    expect(w.screen()).toContain("Plan");
    expect(w.toasts()).toEqual([]);
  });

  it("Exit annotation mode", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });
    await w.annotate();
    await w.globalComment("why");
    await w.pressIcon("message-square");
    const input = w.globalInput()!;
    await w.run(() => input.focus());

    await w.keyDown({ key: "Escape", code: "Escape" });
    expect(w.globalInput()).toBeNull();
    expect(w.annotating()).toBe(true);

    await w.annotate();
    expect(w.annotating()).toBe(false);
    await w.focusPanel();
    await w.toggleAnnotationKey();
    expect(w.annotating()).toBe(true);
    await w.toggleAnnotationKey();
    expect(w.annotating()).toBe(false);
    expect(w.panel().querySelector("[data-annotatable]")).toBeNull();
    expect(w.annotations.get("demo/plan.md")).toHaveLength(1);
  });

  it("Global comment captures non-anchored feedback", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });
    await w.annotate();

    await w.globalComment("too long");

    expect(w.globalInput()).toBeNull();
    const stored = w.appStore.get(w.annotationStores.specAnnotationMapAtom)["demo/plan.md"];
    expect(stored.map((a) => [a.type, a.target, a.content, a.startMeta.parentTagName])).toEqual([
      ["comment", "[global]", "too long", ""],
    ]);
  });

  it("Clear all wipes the current scope", async () => {
    const w = await open({ "demo/plan.md": "# Plan" });
    await w.annotate();
    await w.globalComment("why");

    await w.pressIcon("trash2");

    expect(w.appStore.get(w.annotationStores.specAnnotationMapAtom)["demo/plan.md"]).toEqual([]);
    expect(w.annotations.has("demo/plan.md")).toBe(false);
    expect(w.toasts().join("\n")).toContain("Cleared All annotations removed");
  });
});
