// @vitest-environment happy-dom
import { redo } from "@codemirror/commands";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createSavedText } from "@/lib/savedText";
import { fake } from "@/test/fakeFileBackend";
import { inConflict, openNotes, type ScratchpadWorld } from "@/test/scratchpadWorld";

afterEach(() => void vi.clearAllTimers());

// An immediate answer lands before React renders the state in between, which hides a second create.
function answerAfter(ms: number) {
  for (const [command, handler] of [...fake.handlers]) {
    fake.handlers.set(command, async (args) => {
      const result = await handler(args);
      await new Promise((resolve) => setTimeout(resolve, ms));
      return result;
    });
  }
}

// React renders only when an `act` ends, so one long tick would hold every effect back.
async function settle(w: ScratchpadWorld) {
  for (let ms = 0; ms < 60; ms += 1) await w.tick(1);
}

function expectOneNewEmptyNote(w: ScratchpadWorld) {
  expect(w.called("scratchpad_create_tab")).toBe(1);
  expect([...w.disk.values()]).toEqual([""]);
  expect(w.tabIds()).toEqual([...w.disk.keys()]);
  expect(w.activeTab()).toBe(w.tabIds()[0]);
}

describe("Every way out of the only note", () => {
  it("Discard note on the only note", async () => {
    const w = await openNotes();
    await w.type(" mine");
    await w.outsideDelete("t1");
    await w.tick(1000);
    expect(w.hasButton("Discard note")).toBe(true);
    answerAfter(5);
    await w.press("Discard note");
    await settle(w);
    expectOneNewEmptyNote(w);
  });

  it("Close without saving on the only note", async () => {
    const w = await inConflict();
    await w.closeTab(1);
    await w.tick(1000);
    expect(w.hasButton("Close without saving")).toBe(true);
    answerAfter(5);
    await w.press("Close without saving");
    await settle(w);
    expectOneNewEmptyNote(w);
  });
});

describe("The versions of a conflict", () => {
  it("Undo after Load disk version", async () => {
    const w = await openNotes();
    await w.type(" mine");
    await w.outside("t1", "one theirs");
    await w.press("Load disk version");
    expect(w.text()).toBe("one theirs");
    await w.undo();
    expect(w.text()).toBe("one mine");
    await w.run(() => void redo(w.view()));
    expect(w.text()).toBe("one theirs");
  });

  it("A conflict after a failed save", async () => {
    const w = await openNotes();
    w.failWrites = "disk full";
    await w.type(" mine");
    await w.tick(300);
    expect(w.screen()).toContain("Not saved: disk full");
    await w.outside("t1", "one theirs");
    await w.tick(1000);
    expect(w.screen()).toContain("This note changed on disk. Autosave is paused.");
    expect(w.screen()).not.toContain("Not saved: disk full");
  });

  it("Keep mine after the conflict is gone", async () => {
    vi.useFakeTimers();
    let disk = "one";
    const saved = createSavedText({
      read: async () => disk,
      write: async ({ content, expected }) => {
        if (disk !== expected) return { status: "changed", disk };
        disk = content;
        return { status: "written" };
      },
      delayMs: 300,
      onChange: () => {},
      onMissing: async () => {},
    });
    await saved.open();
    saved.edit("one mine");
    disk = "one theirs";
    await saved.diskChanged();
    disk = "one";
    await saved.diskChanged();
    expect(saved.record?.conflict).toBeNull();
    saved.keepMine();
    await vi.advanceTimersByTimeAsync(300);
    expect(disk).toBe("one mine");
  });
});
