// @vitest-environment happy-dom
import { act } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
  await import("@/components/scratchpad/ScratchpadPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

async function open(notes?: Record<string, string>, rel = "Plan.md") {
  world = await launch(notes);
  await world.openNote(rel);
  return world;
}

describe("Reading view and editor of a vault note", () => {
  it("A note opens in the reading view", async () => {
    const w = await open();

    expect(w.heading()).toBe("Plan");
    expect(w.hasEditor()).toBe(false);
    expect(w.editPressed()).toBe("false");
  });

  it("The key switches to the editor and back", async () => {
    const w = await open();
    await w.focusPanel();

    await w.leaderShiftM();
    expect(w.editorFocused()).toBe(true);
    await w.type("X");
    await w.leaderShiftM();

    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("PlanX");
    expect(w.readingFocused()).toBe(true);
  });

  it("Undo and cursor survive the reading view", async () => {
    const w = await open({ "Plan.md": "ab" });
    await w.edit();
    await w.type("c", 1);

    await w.edit();
    expect(w.hasEditor()).toBe(false);
    await w.edit();

    expect(w.text()).toBe("acb");
    expect(w.cursor()).toBe(2);
    await w.undo();
    expect(w.text()).toBe("ab");
  });

  it("Undo never crosses two notes", async () => {
    const w = await open({ "A.md": "[[B]]\n\n", "B.md": "bee" }, "A.md");
    await w.edit();
    await w.type("A1");
    await w.edit();

    const link = w.reading()!.querySelector("a")!;
    await w.run(() => link.click());
    await w.tick(50);
    await w.edit();
    await w.type("!");
    for (let i = 0; i < 3; i += 1) await w.undo();
    await w.tick(1000);

    expect(w.text()).toBe("bee");
    expect(w.read("B.md")).toBe("bee");
    expect(w.read("A.md")).toBe("[[B]]\n\nA1");
    expect(w.writes.filter((write) => write.path === w.abs("B.md") && write.content.includes("A1"))).toEqual([]);
  });

  it("The editor stays open across a tab switch", async () => {
    const w = await open({ "A.md": "# A", "B.md": "# B" }, "A.md");
    await w.edit();
    await w.openNote("B.md");
    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("B");

    await w.activate("A.md");
    expect(w.text()).toBe("# A");

    await w.activate("B.md");
    w.remove("A.md");
    await w.activate("A.md");
    expect(w.screen()).toContain("This note no longer exists.");
    expect(w.hasEditor()).toBe(false);

    w.outside("A.md", "# Back");
    await w.tick(2100);
    expect(w.heading()).toBe("Back");
    expect(w.hasEditor()).toBe(false);
    expect(w.editPressed()).toBe("false");
    expect(w.writes).toEqual([]);
  });

  it("The scratchpad keeps the key while it has the focus", async () => {
    const w = await open();
    fake.handlers.set("scratchpad_get_path", () => "/scratch/A");
    fake.handlers.set("scratchpad_get_geometry", () => null);
    fake.handlers.set("scratchpad_list_tabs", () => [{ tab_id: "t1", position: 0, last_modified_ms: 0 }]);
    fake.handlers.set("scratchpad_read_tab", () => "## S\nend");
    const [{ ScratchpadPanel }, scratchpad] = await Promise.all([
      import("@/components/scratchpad/ScratchpadPanel"),
      import("@/stores/scratchpad"),
    ]);
    w.mount(createElement(ScratchpadPanel));
    await w.run(() => w.appStore.set(scratchpad.scratchpadOpenAtom, true));
    await w.tick(100);
    const pad = () => document.querySelector<HTMLElement>("[data-floating-panel-id='scratchpad']")!;
    const padLine = () => pad().querySelector(".cm-line")!.textContent;
    await w.run(() => pad().querySelector<HTMLElement>(".cm-content")!.focus());
    // The cursor starts at the end, so the first line shows as live preview.
    expect(padLine()).toBe("S");

    await w.leaderShiftM();

    expect(padLine()).toBe("## S");
    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("Plan");

    await w.focusPanel();
    await w.leaderShiftM();
    expect(w.hasEditor()).toBe(true);
  });

  it("An agent does not open the editor", async () => {
    const w = await open();
    const { runUiAction } = await import("@/lib/ctl/uiAction");
    await w.focusPanel();

    let result: unknown;
    await act(async () => {
      result = runUiAction({ id: "toggle-markdown-preview" });
    });
    await w.tick(50);

    expect(w.hasEditor()).toBe(false);
    expect(result).toMatchObject({ effect: false });

    await w.leaderShiftM();
    expect(w.hasEditor()).toBe(true);
  });

  it("Wikilink navigates within the panel", async () => {
    const w = await open({ "Plan.md": "# Plan\n\n[[Other]] [[Nowhere]]", "Other.md": "# Other" });
    const link = (name: string) =>
      [...w.reading()!.querySelectorAll("a")].find((a) => a.textContent === name)!;

    await w.run(() => void link("Other").dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: true })));
    expect(w.obsidianUris).toHaveLength(1);
    expect(w.obsidianUris[0]).toContain("file=Other");
    expect(w.heading()).toBe("Plan");

    await w.run(() => link("Nowhere").click());
    await w.tick(50);
    expect(w.obsidianUris[1]).toContain("file=Nowhere");
    expect(w.heading()).toBe("Plan");

    await w.edit();
    await w.edit();
    const tabs = () => w.appStore.get(w.rightPanel.activeTabsAtom).map((tab) => tab.id);
    const before = tabs();
    await w.run(() => link("Other").click());
    await w.tick(50);

    expect(tabs()).toEqual(before);
    expect(w.heading()).toBe("Other");
    expect(w.hasEditor()).toBe(false);
    expect(w.editPressed()).toBe("false");
  });
});

describe("Autosave of a vault note", () => {
  it("An edit is saved after a pause", async () => {
    const w = await open({ "Plan.md": "one" });
    await w.edit();
    await w.type(" two");
    await w.tick(250);
    expect(w.writes).toEqual([]);
    await w.tick(1000);

    expect(w.read("Plan.md")).toBe("one two");
    expect(w.writes).toHaveLength(1);
    expect(w.saves[0]).toEqual({ workspaceId: "w1", path: w.abs("Plan.md"), content: "one two", expected: "one" });
  });
});
