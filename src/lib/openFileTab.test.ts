import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "pty") => `${prefix}-test`,
}));

import { findFileTab, openFileTab, type ResolvedPath } from "@/lib/openFileTab";
import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, tabStateMapAtom, type Tab } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

const S = "session-open-file-tab";
const resolved: ResolvedPath = {
  path: "/work/proj/src/a.ts",
  rel: "src/a.ts",
  alias: "/link/proj/src/a.ts",
  line: 42,
};

function fileTab(id: string, path: string, sessionId: string, over: Partial<Tab> = {}): Tab {
  return {
    id,
    type: "file",
    label: "a.ts",
    pinned: true,
    dirty: false,
    category: "document",
    data: { path, sessionId, line: 5 },
    ...over,
  };
}

function seed(tabs: Tab[]) {
  appStore.set(tabStateMapAtom, { [S]: { tabs, activeTabId: null, previewTabId: null } });
}

function fileTabs() {
  return appStore.get(activeTabStateAtom).tabs.filter((t) => t.type === "file");
}

describe("findFileTab", () => {
  it.each([
    ["the relative path", "src/a.ts"],
    ["the canonical absolute path", "/work/proj/src/a.ts"],
    ["the alias", "/link/proj/src/a.ts"],
  ])("matches a tab of the same session opened by %s", (_label, path) => {
    const tab = fileTab(`file:${path}`, path, S);
    expect(findFileTab([tab], S, resolved)).toBe(tab);
  });

  it("does not match a tab that belongs to another session", () => {
    expect(findFileTab([fileTab("file:src/a.ts", "src/a.ts", "S2")], S, resolved)).toBeUndefined();
  });
});

describe("openFileTab", () => {
  beforeEach(() => {
    appStore.set(activeSessionIdAtom, S);
    seed([]);
  });

  it("creates the file browser tab shape when no tab matches", () => {
    openFileTab({ resolved, sessionId: S, line: 42 });
    const tabs = fileTabs();
    expect(tabs).toHaveLength(1);
    expect(tabs[0].id).toBe("file:src/a.ts");
    expect(tabs[0].data).toMatchObject({ path: "src/a.ts", sessionId: S, line: 42 });
  });

  it("moves a clean tab opened by the relative path to the new line", () => {
    seed([fileTab("file:src/a.ts", "src/a.ts", S)]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(fileTabs()).toHaveLength(1);
    expect(fileTabs()[0].data?.line).toBe(42);
    expect(appStore.get(activeTabStateAtom).activeTabId).toBe("file:src/a.ts");
  });

  it("keeps a dirty tab at its line", () => {
    seed([fileTab("file:src/a.ts", "src/a.ts", S, { dirty: true })]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(fileTabs()).toHaveLength(1);
    expect(fileTabs()[0].data?.line).toBe(5);
  });

  it("re-uses a tab that was opened by absolute path", () => {
    seed([fileTab("file:/work/proj/src/a.ts", "/work/proj/src/a.ts", S)]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(fileTabs()).toHaveLength(1);
    expect(fileTabs()[0].data?.line).toBe(42);
  });

  it("re-uses a tab that matches only through the alias", () => {
    seed([fileTab("file:/link/proj/src/a.ts", "/link/proj/src/a.ts", S)]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(fileTabs()).toHaveLength(1);
    expect(fileTabs()[0].data?.line).toBe(42);
  });
});
