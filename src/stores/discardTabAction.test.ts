import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));

import { appStore } from "./jotaiStore";
import { activeSessionIdAtom } from "./workspace";
import { pinnedNotesMapAtom } from "./pinnedNotes";
import { activeTabsAtom, discardTabAction, openTabAction, setDirtyAction } from "./rightPanel";

beforeEach(() => {
  appStore.set(activeSessionIdAtom, "discard-s1");
});

function open(id: string, type: "file" | "obsidiannote", data?: Record<string, unknown>) {
  appStore.set(openTabAction, { tab: { id, type, label: id, data } });
}

describe("discardTabAction", () => {
  it("a dirty tab stays open and reports tab_dirty without discard", () => {
    open("dirty-1", "file");
    appStore.set(setDirtyAction, { tabId: "dirty-1", dirty: true });

    const outcome = appStore.set(discardTabAction, { tabId: "dirty-1", discard: false });

    expect(outcome).toBe("tab_dirty");
    expect(appStore.get(activeTabsAtom).map((t) => t.id)).toContain("dirty-1");
  });

  it("a dirty tab closes when discard is true", () => {
    open("dirty-2", "file");
    appStore.set(setDirtyAction, { tabId: "dirty-2", dirty: true });

    const outcome = appStore.set(discardTabAction, { tabId: "dirty-2", discard: true });

    expect(outcome).toBe("closed");
    expect(appStore.get(activeTabsAtom).map((t) => t.id)).not.toContain("dirty-2");
  });

  it("a pinned note stays open and reports tab_pinned, even with discard", () => {
    open("note-1", "obsidiannote", { path: "notes/a.md" });
    appStore.set(pinnedNotesMapAtom, { "discard-s1": ["notes/a.md"] });

    const plain = appStore.set(discardTabAction, { tabId: "note-1", discard: false });
    const forced = appStore.set(discardTabAction, { tabId: "note-1", discard: true });

    expect(plain).toBe("tab_pinned");
    expect(forced).toBe("tab_pinned");
    expect(appStore.get(activeTabsAtom).map((t) => t.id)).toContain("note-1");
  });

  it("Discard is reported", () => {
    open("dirty-3", "file");
    appStore.set(setDirtyAction, { tabId: "dirty-3", dirty: true });
    open("note-2", "obsidiannote", { path: "notes/b.md" });
    appStore.set(pinnedNotesMapAtom, { "discard-s1": ["notes/b.md"] });

    const dirty = appStore.set(discardTabAction, { tabId: "dirty-3", discard: false });
    const pinned = appStore.set(discardTabAction, { tabId: "note-2", discard: false });
    const discarded = appStore.set(discardTabAction, { tabId: "dirty-3", discard: true });

    expect(dirty).toBe("tab_dirty");
    expect(pinned).toBe("tab_pinned");
    expect(discarded).toBe("closed");
    expect(appStore.get(activeTabsAtom).map((t) => t.id)).not.toContain("dirty-3");
  });

  it("a clean tab closes and defaults to the active tab", () => {
    open("clean-1", "file");

    const outcome = appStore.set(discardTabAction, { discard: false });

    expect(outcome).toBe("closed");
    expect(appStore.get(activeTabsAtom).map((t) => t.id)).not.toContain("clean-1");
  });

  it("reports no_tab when there is nothing to close", () => {
    appStore.set(activeSessionIdAtom, "discard-empty");

    expect(appStore.set(discardTabAction, { discard: false })).toBe("no_tab");
  });
});
