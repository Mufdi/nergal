// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { inConflict, launch, openNotes } from "@/test/scratchpadWorld";

const CHANGED = "This note changed on disk. Autosave is paused.";
const DELETED = "This note was deleted. Autosave is paused.";
const CITED = "> Source: [[Plan]]\n";

afterEach(() => void vi.clearAllTimers());

async function deletedWithUnsaved() {
  const w = await openNotes({ t1: "one", t2: "two" });
  await w.type(" mine");
  await w.outsideDelete("t1");
  await w.tick(1000);
  expect(w.tabIds()).toContain("t1");
  expect(w.screen()).toContain(DELETED);
  return w;
}

describe("The user picks the version of a conflict", () => {
  it("Keep mine writes the editor text", async () => {
    const w = await inConflict();
    expect(w.hasButton("Keep mine")).toBe(true);
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe("one mine");
    expect(w.screen()).not.toContain(CHANGED);
    expect(w.editorFocused()).toBe(true);
  });

  it("Load disk version shows the disk text", async () => {
    const w = await inConflict();
    expect(w.hasButton("Load disk version")).toBe(true);
    const writes = w.called("scratchpad_write_tab");
    await w.press("Load disk version");
    await w.tick(1000);
    expect(w.text()).toBe("one theirs");
    expect(w.screen()).not.toContain(CHANGED);
    expect(w.editorFocused()).toBe(true);
    expect(w.called("scratchpad_write_tab")).toBe(writes);
  });

  it("The disk changes again before the choice", async () => {
    const w = await inConflict();
    expect(w.hasButton("Keep mine")).toBe(true);
    await w.outside("t1", "one again", { report: false });
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe("one again");
    expect(w.text()).toBe("one mine");
    expect(w.screen()).toContain(CHANGED);
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe("one mine");
  });

  it("Equal texts are not a conflict", async () => {
    const w = await openNotes();
    await w.type("!");
    await w.outside("t1", "one!");
    await w.tick(1000);
    expect(w.screen()).not.toMatch(/changed on disk|External change/);
    expect(w.tabMark(1, "unsaved")).toBeNull();
    expect(w.called("scratchpad_write_tab")).toBe(0);
  });

  it("Keep mine restores a deleted note", async () => {
    const w = await deletedWithUnsaved();
    await w.press("Keep mine");
    await w.tick(1000);
    expect(w.tabIds()).toContain("t1");
    expect(w.disk.get("t1")).toBe("one mine");
  });

  it("Discard note drops a deleted note", async () => {
    const w = await deletedWithUnsaved();
    expect(w.hasButton("Discard note")).toBe(true);
    await w.press("Discard note");
    await w.tick(1000);
    expect(w.tabIds()).toEqual(["t2"]);
    expect(w.text()).toBe("two");
    expect(w.editorFocused()).toBe(true);
    expect(w.disk.has("t1")).toBe(false);
  });
});

describe("Reads, errors and bytes", () => {
  it("A failed save keeps the text", async () => {
    const w = await openNotes();
    w.failWrites = "disk full";
    await w.type(" more");
    await w.tick(300);
    expect(w.screen()).toContain("Not saved: disk full");
    expect(w.text()).toBe("one more");
    const writes = w.called("scratchpad_write_tab");
    await w.type("!");
    await w.tick(299);
    expect(w.called("scratchpad_write_tab")).toBe(writes);
    await w.tick(1);
    expect(w.called("scratchpad_write_tab")).toBe(writes + 1);
  });

  it("Line endings are kept", async () => {
    const w = await openNotes({ t1: "a\r\nb" });
    await w.type("!");
    await w.tick(300);
    expect(w.disk.get("t1")).toBe("a\r\nb!");
  });

  it("An unreadable note is not editable", async () => {
    const w = await launch();
    const read = w.hold("scratchpad_read_tab");
    await w.openPanel();
    read.release("permission denied");
    await w.tick(1000);
    expect(w.screen()).toContain("Could not open the note: permission denied");
    expect(w.hasEditor()).toBe(false);
    expect(w.called("scratchpad_write_tab")).toBe(0);
  });

  it("A citation into a note that was never opened", async () => {
    const w = await launch();
    await w.openVaultSearch("Plan");
    await w.cite();
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe(`one\n${CITED}`);
  });

  it("A citation into a note with unsaved text", async () => {
    const w = await openNotes();
    await w.openVaultSearch("Plan");
    await w.type(" mine", "one".length);
    await w.cite();
    await w.tick(1000);
    expect(w.text()).toBe(`one mine\n${CITED}`);
    expect(w.disk.get("t1")).toBe(`one mine\n${CITED}`);
  });
});
