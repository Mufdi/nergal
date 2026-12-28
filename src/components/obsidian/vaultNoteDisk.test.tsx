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

const CHANGED = "This note changed on disk. Autosave is paused.";
const DELETED = "This note was deleted. Autosave is paused.";
const GONE = "This note no longer exists.";

async function editing(text: string) {
  world = await launch({ "Plan.md": text });
  await world.openNote("Plan.md");
  await world.edit();
  return world;
}

/// `mine` in the editor against `theirs` on disk.
async function inConflict() {
  const w = await editing("old");
  await w.replace("mine");
  w.outside("Plan.md", "theirs");
  await w.tick(2100);
  return w;
}

describe("Outside changes of an open vault note", () => {
  it("An outside change shows without unsaved text", async () => {
    world = await launch({ "Plan.md": "old" });
    const w = world;
    await w.openNote("Plan.md");

    w.outside("Plan.md", "new");
    await w.tick(2100);
    expect(w.shown()).toContain("new");

    await w.edit();
    w.outside("Plan.md", "newer");
    await w.tick(2100);
    expect(w.text()).toBe("newer");
    expect(w.saves).toEqual([]);
  });

  it("An outside change with unsaved text asks", async () => {
    const w = await inConflict();

    expect(w.screen()).toContain(CHANGED);
    expect(w.hasButton("Keep mine")).toBe(true);
    expect(w.hasButton("Load disk version")).toBe(true);
    await w.tick(5000);
    expect(w.read("Plan.md")).toBe("theirs");
    expect(w.text()).toBe("mine");
    expect(w.writes).toEqual([]);
  });

  it("The file changes right before a save", async () => {
    const w = await editing("old");
    await w.replace("mine");
    // A held read keeps the poll from reporting the change first.
    w.hold("read_vault_note");
    w.outside("Plan.md", "theirs");
    await w.tick(400);

    expect(w.saves.map((save) => [save.content, save.expected])).toEqual([["mine", "old"]]);
    expect(w.read("Plan.md")).toBe("theirs");
    expect(w.screen()).toContain(CHANGED);
    expect(w.hasButton("Keep mine")).toBe(true);
    expect(w.hasButton("Load disk version")).toBe(true);
    expect(w.text()).toBe("mine");
  });

  it("The user picks a version of a note", async () => {
    const w = await inConflict();
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.read("Plan.md")).toBe("mine");
    expect(w.editorFocused()).toBe(true);

    await w.replace("mine again");
    w.outside("Plan.md", "theirs");
    await w.tick(2100);
    const writes = w.writes.length;
    await w.press("Load disk version");
    await w.tick(3000);

    expect(w.text()).toBe("theirs");
    expect(w.read("Plan.md")).toBe("theirs");
    expect(w.writes).toHaveLength(writes);
    expect(w.editorFocused()).toBe(true);
    expect(w.screen()).not.toContain(CHANGED);
  });

  it("A deleted note without unsaved text", async () => {
    const w = await editing("old");
    await w.run(() => w.view().focus());
    expect(w.editorFocused()).toBe(true);
    const content = w.view().contentDOM;

    w.remove("Plan.md");
    await w.tick(2100);
    expect(w.screen()).toContain(GONE);
    expect(w.hasEditor()).toBe(false);
    expect(w.shown()).not.toContain("old");
    expect(w.files.has(w.abs("Plan.md"))).toBe(false);
    expect(content.contains(w.active())).toBe(false);
    expect(w.panel().contains(w.active())).toBe(true);

    for (const key of ["p", "o", "x"]) await w.typeKey(key);
    await w.tick(1000);
    expect(content.textContent ?? "").not.toMatch(/[pox]old|old[pox]/);
    expect(w.called("pin_vault_note")).toEqual([]);
    expect(w.obsidianUris).toEqual([]);
    expect(w.saves).toEqual([]);

    w.outside("Plan.md", "back");
    await w.tick(2100);
    expect(w.shown()).toContain("back");
    expect(w.hasEditor()).toBe(false);
    expect(w.editPressed()).toBe("false");

    await w.focusPanel();
    await w.typeKey("p");
    expect(w.called("pin_vault_note")).toHaveLength(1);
  });

  it("A deleted note with unsaved text", async () => {
    const w = await editing("old");
    await w.replace("mine");
    w.remove("Plan.md");
    await w.tick(2100);
    expect(w.screen()).toContain(DELETED);
    await w.tick(3000);
    expect(w.read("Plan.md")).toBeNull();
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.read("Plan.md")).toBe("mine");
    expect(w.text()).toBe("mine");

    await w.replace("dropped");
    w.remove("Plan.md");
    await w.tick(2100);
    expect(w.screen()).toContain(DELETED);
    const writes = w.writes.length;
    await w.press("Discard note");
    await w.tick(3000);

    expect(w.screen()).toContain(GONE);
    expect(w.hasEditor()).toBe(false);
    expect(w.read("Plan.md")).toBeNull();
    expect(w.writes).toHaveLength(writes);

    w.outside("Plan.md", "back");
    await w.tick(2100);
    expect(w.shown()).toContain("back");
    expect(w.hasEditor()).toBe(false);
  });

  it("A deleted note returns with its old text", async () => {
    const w = await editing("old");
    await w.replace("mine");
    w.remove("Plan.md");
    await w.tick(2100);
    expect(w.screen()).toContain(DELETED);

    w.outside("Plan.md", "old");
    await w.tick(2100);
    expect(w.screen()).not.toContain(DELETED);
    await w.tick(1000);
    expect(w.read("Plan.md")).toBe("mine");
  });

  it("An unreachable vault is not a deletion", async () => {
    const w = await editing("old");
    await w.replace("mine");
    w.unreachable = true;
    await w.tick(400);

    expect(w.screen()).toContain("Not saved:");
    expect(w.screen()).toContain("failed to resolve the vault");
    await w.tick(5000);
    expect(w.text()).toBe("mine");
    expect(w.screen()).not.toContain(DELETED);
    expect(w.screen()).not.toContain(GONE);
  });
});

describe("A failed save", () => {
  it("A read-only file gets one write, not one each 2 s", async () => {
    const w = await editing("old");
    w.failWrites = "Permission denied (os error 13)";
    await w.replace("mine");
    await w.tick(11_000);

    expect(w.saves).toHaveLength(1);
    expect(w.screen()).toContain("Not saved: Permission denied (os error 13)");

    await w.type("!");
    await w.tick(1000);
    expect(w.saves).toHaveLength(2);
  });
});
