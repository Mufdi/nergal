// @vitest-environment happy-dom
import { act } from "@testing-library/react";
import { redo, undo } from "@codemirror/commands";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { launch, tabIdOf, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
  vi.restoreAllMocks();
});

const OFFER = "Pinned note updated";

async function editing(text: string, rel = "Plan.md") {
  world = await launch({ [rel]: text });
  await world.openNote(rel);
  await world.edit();
  return world;
}

describe("Vault note store", () => {
  it("brings the own text back with one undo after `Load disk version`", async () => {
    const w = await editing("old");
    await w.replace("mine");
    w.outside("Plan.md", "theirs");
    await w.tick(2100);
    await w.press("Load disk version");
    await w.tick(100);
    expect(w.text()).toBe("theirs");

    await act(async () => void undo(w.view()));
    expect(w.text()).toBe("mine");
    await act(async () => void redo(w.view()));
    expect(w.text()).toBe("theirs");
  });

  it("keeps an outside change that nobody chose out of the undo history", async () => {
    const w = await editing("old");
    w.outside("Plan.md", "theirs");
    await w.tick(2100);

    await act(async () => void undo(w.view()));
    expect(w.text()).toBe("theirs");
  });

  it("stops reading a note once nothing shows it", async () => {
    const w = await editing("old");
    await w.closeTab("Plan.md");
    await w.tick(100);
    const reads = w.called("read_vault_note").length;
    await w.tick(10_000);

    expect(w.called("read_vault_note")).toHaveLength(reads);
  });

  it("logs a note that cannot be read once, not on each pass", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    world = await launch({ "Plan.md": "bytes" });
    world.invalid.add(world.abs("Plan.md"));
    await world.openNote("Plan.md");
    await world.tick(10_000);

    expect(warn.mock.calls.filter(([message]) => message === "[savedDocs] read failed:")).toHaveLength(1);
    expect(world.screen()).toContain("Could not open the note:");
  });

  it("moves the focus of a link into the panel when the note goes", async () => {
    world = await launch({ "Plan.md": "[[Other]]" });
    const w = world;
    await w.openNote("Plan.md");
    await w.run(() => w.reading()!.querySelector("a")!.focus());

    w.remove("Plan.md");
    await w.tick(2100);

    expect(w.panel().contains(w.active())).toBe(true);
    expect(w.active()).not.toBe(document.body);
  });

  it("forgets the editor of a tab that is reopened", async () => {
    const w = await editing("old");
    await w.closeTab("Plan.md");
    await w.run(() => void w.appStore.set(w.rightPanel.reopenTabAction));
    await w.tick(50);

    expect(w.hasEditor()).toBe(false);
    const tab = w.appStore.get(w.rightPanel.activeTabsAtom).find((t) => t.id === tabIdOf(w.abs("Plan.md")));
    expect(tab?.data?.editing).toBeUndefined();
  });
});

describe("A held re-inject offer", () => {
  it("counts the pins of the session record when none are loaded", async () => {
    const w = await editing("one");
    await w.pin("s1", "Plan.md");
    await w.type(" two");
    await w.tick(1000);
    await w.run(() => {
      w.appStore.set(w.pinnedNotes.pinnedNotesMapAtom, {});
      w.appStore.set(w.workspace.workspacesAtom, (workspaces) =>
        workspaces.map((ws) => ({
          ...ws,
          sessions: ws.sessions.map((s) => ({ ...s, pinned_note_paths: [w.abs("Plan.md")] })),
        })),
      );
    });
    await w.edit();
    await w.tick(3000);

    expect(w.raisedToasts(OFFER)).toHaveLength(1);
  });

  it("stays held when the editor opens again before the release", async () => {
    const w = await editing("one");
    await w.pin("s1", "Plan.md");
    await w.type(" two");
    await w.tick(1000);
    await w.edit();
    await w.tick(500);
    await w.edit();
    await w.tick(5000);

    expect(w.raisedToasts(OFFER)).toEqual([]);
  });

  it("shows once the tab of the editor is left", async () => {
    world = await launch({ "Plan.md": "one", "Other.md": "two" });
    const w = world;
    await w.pin("s1", "Plan.md");
    await w.openNote("Plan.md");
    await w.edit();
    await w.type(" two");
    await w.openNote("Other.md");
    await w.tick(3000);

    expect(w.raisedToasts(OFFER)).toHaveLength(1);
  });
});
