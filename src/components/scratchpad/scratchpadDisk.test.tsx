// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { launch, openNotes, type ScratchpadWorld } from "@/test/scratchpadWorld";

const CHANGED = "This note changed on disk. Autosave is paused.";
const DELETED = "This note was deleted. Autosave is paused.";
const ANY_NOTICE = /changed on disk|was deleted|External change|Not saved/;

afterEach(() => void vi.clearAllTimers());

describe("Atomic autosave", () => {
  it("Debounced autosave", async () => {
    const w = await openNotes();
    await w.type(" more");
    await w.tick(299);
    expect(w.disk.get("t1")).toBe("one");
    await w.tick(1);
    expect(w.disk.get("t1")).toBe("one more");
    await w.tick(1000);
    expect(w.writes).toHaveLength(1);
  });
});

describe("The editor follows the file", () => {
  it("External edit refreshes a clean buffer", async () => {
    const w = await openNotes({ t1: "one\ntwo" });
    expect(w.cursor()).toBe("one\ntwo".length);
    await w.outside("t1", "zero\none\ntwo");
    expect(w.text()).toBe("zero\none\ntwo");
    expect(w.cursor()).toBe("zero\none\ntwo".length);
    await w.tick(300);
    expect(w.writes).toEqual([]);
    expect(w.disk.get("t1")).toBe("zero\none\ntwo");
  });

  it("External edit on a dirty buffer raises a soft conflict", async () => {
    const w = await openNotes();
    await w.type(" mine");
    await w.outside("t1", "one theirs");
    expect(w.screen()).toContain(CHANGED);
    expect([w.hasButton("Keep mine"), w.hasButton("Load disk version")]).toEqual([true, true]);
    await w.tick(300);
    expect(w.text()).toBe("one mine");
    expect(w.disk.get("t1")).toBe("one theirs");
  });

  it("Own-writes are suppressed", async () => {
    const w = await openNotes({ t1: "a" });
    w.reportWrites = false;
    await w.type("b");
    await w.tick(300);
    expect(w.disk.get("t1")).toBe("ab");
    await w.type("c");
    await w.run(() => w.report("scratchpad:tab-changed", "t1"));
    expect(w.text()).toBe("abc");
    expect(w.screen()).not.toMatch(ANY_NOTICE);
    await w.tick(300);
    expect(w.disk.get("t1")).toBe("abc");
  });

  async function typedAndSaved(w: ScratchpadWorld, text: string, saved: string) {
    await w.type(text);
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe(saved);
  }

  it("A return to an earlier text is an outside change", async () => {
    const w = await openNotes({ t1: "" });
    await typedAndSaved(w, "a", "a");
    await typedAndSaved(w, "b", "ab");
    await w.outside("t1", "a");
    expect(w.text()).toBe("a");
  });

  it("A return to the last text of the editor is an outside change", async () => {
    const w = await openNotes({ t1: "a" });
    await typedAndSaved(w, "b", "ab");
    await w.outside("t1", "x");
    expect(w.text()).toBe("x");
    await w.outside("t1", "ab");
    expect(w.text()).toBe("ab");
  });
});

describe("Interleavings of the save", () => {
  it("The disk changes before the watcher reports it", async () => {
    const w = await openNotes();
    await w.outside("t1", "one theirs", { report: false });
    await w.type(" mine");
    await w.tick(300);
    expect(w.disk.get("t1")).toBe("one theirs");
    expect(w.text()).toBe("one mine");
    expect(w.screen()).toContain(CHANGED);
  });

  it("Typing during a save", async () => {
    const w = await openNotes({ t1: "a" });
    const first = w.hold("scratchpad_write_tab");
    await w.type("1");
    await w.tick(300);
    expect(first.started).toBe(true);
    await w.type("2");
    await w.tick(300);
    expect(w.called("scratchpad_write_tab")).toBe(1);
    first.release();
    await w.tick(1000);
    expect(w.called("scratchpad_write_tab")).toBe(2);
    expect(w.disk.get("t1")).toBe("a12");
  });

  it("An outside change during a save", async () => {
    const w = await openNotes();
    const answer = w.holdAnswer("scratchpad_write_tab");
    await w.type(" mine");
    await w.tick(300);
    expect(w.disk.get("t1")).toBe("one mine");
    await w.outside("t1", "one theirs");
    answer.release();
    await w.tick(1000);
    expect(w.text()).toBe("one theirs");
    expect(w.disk.get("t1")).toBe("one theirs");
  });
});

describe("Interleavings of the read", () => {
  it("Typing during a refresh", async () => {
    const w = await openNotes();
    const read = w.hold("scratchpad_read_tab");
    await w.outside("t1", "one theirs");
    expect(read.started).toBe(true);
    await w.type(" mine");
    read.release();
    await w.tick(1000);
    expect(w.text()).toBe("one mine");
    expect(w.screen()).toContain(CHANGED);
    expect(w.disk.get("t1")).toBe("one theirs");
  });

  it("A late read of an old text is ignored", async () => {
    const w = await openNotes();
    const read = w.holdAnswer("scratchpad_read_tab");
    await w.run(() => w.report("scratchpad:tab-changed", "t1"));
    expect(w.called("scratchpad_read_tab")).toBe(2);
    await w.type(" mine");
    await w.tick(300);
    read.release();
    await w.tick(1000);
    expect(w.text()).toBe("one mine");
    expect(w.disk.get("t1")).toBe("one mine");
  });

  it("Two reads answer in reverse order", async () => {
    const w = await openNotes();
    const first = w.holdAnswer("scratchpad_read_tab");
    await w.outside("t1", "two");
    const second = w.holdAnswer("scratchpad_read_tab");
    await w.outside("t1", "three");
    second.release();
    await w.tick();
    first.release();
    await w.tick(1000);
    expect(w.text()).toBe("three");
  });

  it("Undo after an outside change", async () => {
    const w = await openNotes();
    await w.type("X");
    await w.tick(1000);
    expect(w.disk.get("t1")).toBe("oneX");
    await w.outside("t1", "zero\noneX");
    await w.undo();
    expect(w.text()).toBe("zero\none");
  });

  it("A note deleted outside without unsaved text", async () => {
    const w = await openNotes({ t1: "one", t2: "two" });
    await w.outsideDelete("t1");
    await w.tick(300);
    expect(w.tabIds()).toEqual(["t2"]);
    expect(w.text()).toBe("two");
    expect(w.disk.has("t1")).toBe(false);
  });

  it("Typing while a deleted note leaves the list", async () => {
    const w = await launch({ t1: "one", t2: "two" });
    await w.openPanel();
    const list = w.hold("scratchpad_list_tabs");
    await w.outsideDelete("t1");
    await w.type(" mine");
    list.release();
    await w.tick(1000);
    expect(w.tabIds()).toContain("t1");
    expect(w.text()).toBe("one mine");
    expect(w.screen()).toContain(DELETED);
  });
});
