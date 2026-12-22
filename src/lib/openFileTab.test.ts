import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "pty") => `${prefix}-test`,
}));

import { findFileTab, openFileTab, type ResolvedPath } from "@/lib/openFileTab";
import { appStore } from "@/stores/jotaiStore";
import { activeTabStateAtom, tabStateMapAtom, type Tab } from "@/stores/rightPanel";
import { activeSessionIdAtom, workspacesAtom, type Session, type Workspace } from "@/stores/workspace";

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

  it("A tab opened elsewhere is the same tab", () => {
    const foreign = fileTab("file:other-session:src/a.ts", "src/a.ts", "other-session");
    for (const [id, path] of [
      ["file:src/a.ts", "src/a.ts"],
      ["file:/work/proj/src/a.ts", "/work/proj/src/a.ts"],
    ]) {
      seed([fileTab(id, path, S), foreign]);
      openFileTab({ resolved, sessionId: S, line: 42 });
      const own = fileTabs().filter((t) => t.data?.sessionId === S);
      expect(own).toHaveLength(1);
      expect(own[0].data?.line).toBe(42);
      expect(appStore.get(activeTabStateAtom).activeTabId).toBe(id);
      expect(fileTabs().find((t) => t.id === foreign.id)).toBe(foreign);
    }
  });

  it("re-uses a tab that matches only through the alias", () => {
    seed([fileTab("file:/link/proj/src/a.ts", "/link/proj/src/a.ts", S)]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(fileTabs()).toHaveLength(1);
    expect(fileTabs()[0].data?.line).toBe(42);
  });
});

describe("openFileTab across sessions", () => {
  const S2 = "session-other";
  const session = (id: string, worktree: string | null, workspace = "w1"): Session => ({
    id,
    name: id,
    workspace_id: workspace,
    worktree_path: worktree,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  });

  function seedBoth(active: Tab[], other: Tab[]) {
    appStore.set(tabStateMapAtom, {
      [S]: { tabs: active, activeTabId: null, previewTabId: null },
      [S2]: { tabs: other, activeTabId: null, previewTabId: null },
    });
  }

  function seedWorkspaces(a: Session, b: Session) {
    appStore.set(workspacesAtom, [
      { id: "w1", name: "w1", repo_path: "repo", sessions: [a, b], created_at: 1, is_git: true } as Workspace,
    ]);
  }

  beforeEach(() => {
    appStore.set(activeSessionIdAtom, S);
    appStore.set(workspacesAtom, []);
    seed([]);
  });

  it("gives a clean tab of another session its own second tab and leaves the first untouched", () => {
    const other = fileTab("file:src/a.ts", "src/a.ts", S2);
    seed([other]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    const tabs = fileTabs();
    expect(tabs.map((t) => t.id)).toEqual(["file:src/a.ts", `file:${S}:src/a.ts`]);
    expect(tabs[0].data).toMatchObject({ sessionId: S2, line: 5 });
    expect(tabs[1].data).toMatchObject({ sessionId: S, line: 42 });
    expect(appStore.get(activeTabStateAtom).activeTabId).toBe(`file:${S}:src/a.ts`);
  });

  it("activates a dirty tab that lives in another session instead of opening a second editor", () => {
    seedBoth([], [fileTab("file:/work/proj/src/a.ts", "/work/proj/src/a.ts", S2, { dirty: true })]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(appStore.get(tabStateMapAtom)[S].tabs).toHaveLength(0);
    expect(appStore.get(activeSessionIdAtom)).toBe(S2);
    const state = appStore.get(tabStateMapAtom)[S2];
    expect(state.tabs).toHaveLength(1);
    expect(state.activeTabId).toBe("file:/work/proj/src/a.ts");
    expect(state.tabs[0].data).toMatchObject({ sessionId: S2, line: 5 });
  });

  it("matches a dirty relative-path tab of another session only when both share one base", () => {
    const dirty = fileTab("file:src/a.ts", "src/a.ts", S2, { dirty: true });
    seedWorkspaces(session(S, null), session(S2, null));
    seedBoth([], [dirty]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(appStore.get(tabStateMapAtom)[S].tabs).toHaveLength(0);
    expect(appStore.get(activeSessionIdAtom)).toBe(S2);

    appStore.set(activeSessionIdAtom, S);
    seedWorkspaces(session(S, "/wt/one"), session(S2, "/wt/two"));
    seedBoth([], [dirty]);
    openFileTab({ resolved, sessionId: S, line: 42 });
    expect(appStore.get(tabStateMapAtom)[S].tabs).toHaveLength(1);
    expect(appStore.get(activeSessionIdAtom)).toBe(S);
  });
});

