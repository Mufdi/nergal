// @vitest-environment happy-dom
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { inConflict, openNotes } from "@/test/scratchpadWorld";

const UNSAVED_REFUSAL = "A scratchpad note has unsaved text. Resolve it first.";
const TWO_NOTES = { t1: "one", t2: "two" };

afterEach(() => void vi.clearAllTimers());

// The first import of the app and settings trees outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/App");
  await import("@/components/settings/SettingsPanel");
}, 120_000);

describe("Every way out", () => {
  it("A tab switch right after typing", async () => {
    const w = await openNotes(TWO_NOTES);
    await w.type(" more");
    await w.tick(100);
    await w.switchTab(2);
    await w.tick(1000);
    expect([w.disk.get("t1"), w.disk.get("t2")]).toEqual(["one more", "two"]);

    await w.type("!");
    await w.tick(100);
    await w.switchTab(1);
    await w.type("?");
    await w.tick(100);
    await w.switchTab(2);
    await w.tick(1000);
    expect([w.disk.get("t1"), w.disk.get("t2")]).toEqual(["one more?", "two!"]);
  });

  it("Closing the panel right after typing", async () => {
    const w = await openNotes();
    await w.type(" more");
    await w.tick(100);
    await w.pressEscape();
    await w.tick(1000);
    expect(w.hasEditor()).toBe(false);
    expect(w.disk.get("t1")).toBe("one more");
  });

  it("A theme change keeps the edit", async () => {
    const w = await openNotes();
    await w.type(" more");
    await w.select(5);
    await w.tick(100);
    await w.theme("v1-light");
    expect(w.text()).toBe("one more");
    expect(w.cursor()).toBe(5);
    await w.undo();
    expect(w.text()).toBe("one");
  });

  it("A conflict waits in its tab", async () => {
    const w = await inConflict(TWO_NOTES);
    await w.switchTab(2);
    expect(w.tabMark(1, "changed on disk")).not.toBeNull();
    await w.switchTab(1);
    await w.tick(1000);
    expect(w.screen()).toContain("This note changed on disk. Autosave is paused.");
    expect(w.text()).toBe("one mine");
    expect(w.disk.get("t1")).toBe("one theirs");
  });

  it("Closing a tab saves first", async () => {
    const w = await openNotes(TWO_NOTES);
    await w.type(" more");
    await w.tick(100);
    await w.closeTab(1);
    await w.tick(1000);
    await w.restoreTab();
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe("one more");
    expect(w.text()).toBe("one more");
  });

  it("Closing a tab with a conflict asks", async () => {
    const w = await inConflict(TWO_NOTES);
    await w.switchTab(2);
    await w.closeTab(1);
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t1", "t2"]);
    expect(w.activeTab()).toBe("t1");
    expect(w.hasButton("Close without saving")).toBe(true);

    await w.closeTab(1);
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t1", "t2"]);
    expect(w.called("scratchpad_close_tab")).toBe(0);

    await w.press("Close without saving");
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t2"]);
    expect(w.trash.get("t1")).toBe("one theirs");
  });

  it("Closing a tab after a failed save asks", async () => {
    const w = await openNotes(TWO_NOTES);
    w.failWrites = "disk full";
    await w.type(" more");
    await w.tick(300);
    expect(w.screen()).toContain("Not saved: disk full");
    await w.switchTab(2);
    await w.closeTab(1);
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t1", "t2"]);
    expect(w.activeTab()).toBe("t1");
    expect(w.screen()).toContain("Not saved: disk full");
    expect(w.hasButton("Close without saving")).toBe(true);

    await w.press("Close without saving");
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t2"]);
    expect(w.trash.get("t1")).toBe("one");
  });

  it("Quitting right after typing", async () => {
    const w = await openNotes();
    await w.mountApp();
    await w.type(" more");
    await w.tick(100);
    const gone = await w.quit();
    expect(gone.disk.get("t1")).toBe("one more");
  }, 60_000);

  it("Quitting with a conflict", async () => {
    const w = await inConflict();
    await w.mountApp();
    const gone = await w.quit();
    expect(gone.disk.get("t1")).toBe("one theirs");
    expect(gone.copies.map((c) => [c.content, c.announcedAt])).toEqual([["one mine", null]]);
  }, 60_000);

  it("Changing the folder with unsaved text", async () => {
    const w = await openNotes();
    await w.openFolderSettings("/scratch/B");
    await w.type(" more");
    await w.tick(100);
    await w.applyFolder();
    await w.tick(1000);
    expect(w.folderChanges.map((c) => c.notes.t1)).toEqual(["one more"]);
  }, 60_000);

  it("Changing the folder with a conflict", async () => {
    const w = await inConflict();
    await w.openFolderSettings("/scratch/B");
    await w.applyFolder();
    await w.tick(1000);
    expect(w.folderChanges).toEqual([]);
    expect(w.toasts().join("\n")).toContain(UNSAVED_REFUSAL);
  }, 60_000);
});
