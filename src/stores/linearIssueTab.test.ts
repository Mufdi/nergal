// API assumed: openLinearIssueTabAction (write-only atom, arg issueId) exported from "./linear";
// opens tab { id: "linear-issue:<id>", type: "linear-issue", label, data: { issueId } } via
// openTabAction; LINEAR_ACTION_LABELS.openAsTab === "Open as tab (T)".
import { beforeEach, describe, expect, it, vi } from "vitest";
import { atom, createStore } from "jotai";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve()));
const toasts = vi.hoisted(() => ({ calls: [] as unknown[] }));
vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn() }));
vi.mock("./toast", () => ({
  toastsAtom: atom(null, (_get, _set, toast: unknown) => {
    toasts.calls.push(toast);
  }),
}));

import {
  LINEAR_ACTION_LABELS,
  linearIssuesAtom,
  openLinearIssueTabAction,
  type IssueView,
} from "./linear";
import { activeTabStateAtom, tabStateMapAtom } from "./rightPanel";
import { activeSessionIdAtom } from "./workspace";

function issue(id: string, over: Partial<IssueView> = {}): IssueView {
  return { id, teamId: "t1", title: `Title ${id}`, priority: 0, ...over } as IssueView;
}

describe("openLinearIssueTabAction", () => {
  let store: ReturnType<typeof createStore>;

  beforeEach(() => {
    toasts.calls.length = 0;
    store = createStore();
    store.set(activeSessionIdAtom, "s1");
    store.set(linearIssuesAtom, [
      issue("a", { identifier: "FRI-1", title: "Alpha" }),
      issue("b", { identifier: "FRI-2", title: "Beta" }),
      issue("c", { title: "No identifier" }),
    ]);
  });

  it("opens a linear-issue tab with id, type and data, and activates it", () => {
    store.set(openLinearIssueTabAction, "a");
    const state = store.get(activeTabStateAtom);
    expect(state.tabs).toHaveLength(1);
    expect(state.tabs[0]).toMatchObject({
      id: "linear-issue:a",
      type: "linear-issue",
      data: { issueId: "a" },
    });
    expect(state.activeTabId).toBe("linear-issue:a");
  });

  it("reopening reactivates the existing tab without duplicating it", () => {
    store.set(openLinearIssueTabAction, "a");
    store.set(openLinearIssueTabAction, "b");
    expect(store.get(activeTabStateAtom).activeTabId).toBe("linear-issue:b");
    store.set(openLinearIssueTabAction, "a");
    const state = store.get(activeTabStateAtom);
    expect(state.tabs).toHaveLength(2);
    expect(state.activeTabId).toBe("linear-issue:a");
  });

  it("several issues coexist as tabs", () => {
    store.set(openLinearIssueTabAction, "a");
    store.set(openLinearIssueTabAction, "b");
    expect(store.get(activeTabStateAtom).tabs.map((t) => t.id)).toEqual([
      "linear-issue:a",
      "linear-issue:b",
    ]);
  });

  it("labels the tab with identifier and title when the issue is in the mirror", () => {
    store.set(openLinearIssueTabAction, "a");
    expect(store.get(activeTabStateAtom).tabs[0]?.label).toBe("FRI-1 Alpha");
  });

  it("labels with the title alone when the identifier is missing", () => {
    store.set(openLinearIssueTabAction, "c");
    expect(store.get(activeTabStateAtom).tabs[0]?.label).toBe("No identifier");
  });

  it('labels the tab "Issue" when the issue is not in the mirror', () => {
    store.set(openLinearIssueTabAction, "ghost");
    expect(store.get(activeTabStateAtom).tabs[0]?.label).toBe("Issue");
  });

  it("without an active session shows a toast and creates no tab", () => {
    store.set(activeSessionIdAtom, null);
    store.set(openLinearIssueTabAction, "a");
    expect(toasts.calls).toHaveLength(1);
    expect(toasts.calls[0]).toMatchObject({
      message: "Open as tab",
      type: "info",
    });
    expect(store.get(tabStateMapAtom)).toEqual({});
  });

  it("does not toast when a session is active", () => {
    store.set(openLinearIssueTabAction, "a");
    expect(toasts.calls).toHaveLength(0);
  });

  it("advertises the contextual key in the action label", () => {
    expect(LINEAR_ACTION_LABELS.openAsTab).toBe("Open as tab (T)");
  });
});
