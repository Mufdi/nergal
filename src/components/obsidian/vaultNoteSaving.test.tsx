// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

async function open(notes: Record<string, string>, rel = "Plan.md") {
  world = await launch(notes);
  await world.openNote(rel);
  return world;
}

describe("Autosave of a vault note", () => {
  it("An edit of the body keeps the frontmatter bytes", async () => {
    const w = await open({ "Plan.md": "---\r\ntags:   [a]\r\n---\r\nBody\r\n" });
    await w.edit();
    await w.type("!", w.text().indexOf("Body") + 4);
    await w.tick(1000);

    expect(w.read("Plan.md")).toBe("---\r\ntags:   [a]\r\n---\r\nBody!\r\n");
  });

  it("Showing a note never writes it", async () => {
    const w = await open({ "Plan.md": "---\r\ntags: a\r\n---\r\n# Plan\r\n" });
    await w.edit();
    await w.press("Live preview");
    await w.press("Live preview");
    await w.edit();
    await w.tick(1000);
    await w.closeTab("Plan.md");
    await w.tick(3000);

    expect(w.saves).toEqual([]);

    await w.openNote("Plan.md");
    await w.edit();
    await w.type("x");
    await w.tick(1000);
    expect(w.saves).toHaveLength(1);
  });

  it("Ctrl+S saves a note at once", async () => {
    const w = await open({ "Plan.md": "one" });
    await w.edit();
    await w.type("!");
    await w.run(() => w.view().focus());
    await w.ctrlS();
    await w.tick(50);

    expect(w.saves.map((save) => save.content)).toEqual(["one!"]);

    await w.tick(1000);
    await w.type("?");
    await w.focusPanel();
    await w.ctrlS();
    await w.tick(50);

    expect(w.saves.map((save) => save.content)).toEqual(["one!", "one!?"]);
  });
});

const ISSUE = "Projects/Demo/Linear/FRI-7.md";
const ISSUE_REASON = "Issue notes are edited in the Linear panel.";
const MIXED_REASON = "This note mixes line endings. Edit it in Obsidian.";

describe("What can be edited in the vault", () => {
  it("An issue note is read-only", async () => {
    const w = await open({ [ISSUE]: "# Issue" }, ISSUE);
    await w.focusPanel();

    expect(w.editDisabled()).toBe(true);
    expect(await w.editReason()).toContain(ISSUE_REASON);

    await w.focusPanel();
    await w.leaderShiftM();

    expect(w.hasEditor()).toBe(false);
    expect(w.heading()).toBe("Issue");
    expect(w.toasts().join("\n")).toContain(ISSUE_REASON);
    expect(w.saves).toEqual([]);
  });

  it("A note with mixed line endings is read-only", async () => {
    const w = await open({ "Plan.md": "a\r\nb\nc", "Ok.md": "a\r\nb\r\nc" });

    expect(w.editDisabled()).toBe(true);
    expect(await w.editReason()).toContain(MIXED_REASON);
    await w.focusPanel();
    await w.leaderShiftM();
    expect(w.hasEditor()).toBe(false);
    expect(w.toasts().join("\n")).toContain(MIXED_REASON);

    await w.openNote("Ok.md");
    expect(w.editDisabled()).toBe(false);
    expect(w.saves).toEqual([]);
  });

  it("A note that cannot be read is not editable", async () => {
    world = await launch({ "Plan.md": "bytes" });
    const w = world;
    w.invalid.add(w.abs("Plan.md"));
    await w.openNote("Plan.md");
    await w.focusPanel();
    await w.leaderShiftM();
    await w.tick(3000);

    expect(w.screen()).toContain("Could not open the note:");
    expect(w.screen()).toContain("stream did not contain valid UTF-8");
    expect(w.hasEditor()).toBe(false);
    expect(w.saves).toEqual([]);
  });
});
