import { beforeEach, describe, expect, it, vi } from "vitest";
import { atom, createStore } from "jotai";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(() => Promise.resolve()), listen: vi.fn() }));
vi.mock("./toast", () => ({ toastsAtom: atom(null, () => {}) }));

import { linearIssuesAtom, openLinearIssueTabAction, type IssueView } from "./linear";
import { activeTabStateAtom } from "./rightPanel";
import { activeSessionIdAtom } from "./workspace";

describe("openLinearIssueTabAction label snapshot", () => {
  let store: ReturnType<typeof createStore>;

  beforeEach(() => {
    store = createStore();
    store.set(activeSessionIdAtom, "s1");
    store.set(linearIssuesAtom, [
      { id: "a", teamId: "t", title: "Alpha", identifier: "FRI-1", priority: 0 } as IssueView,
    ]);
  });

  function labelOf(id: string) {
    return store.get(activeTabStateAtom).tabs.find((t) => t.id === `linear-issue:${id}`)?.label;
  }

  it("uses the snapshot when the issue is not in the mirror", () => {
    store.set(openLinearIssueTabAction, "stale", { identifier: "FRI-9", title: "Sub" });
    expect(labelOf("stale")).toBe("FRI-9 Sub");
  });

  it("prefers the mirror over the snapshot", () => {
    store.set(openLinearIssueTabAction, "a", { identifier: "X-1", title: "Other" });
    expect(labelOf("a")).toBe("FRI-1 Alpha");
  });

  it("falls back to Issue without mirror or snapshot", () => {
    store.set(openLinearIssueTabAction, "ghost");
    expect(labelOf("ghost")).toBe("Issue");
  });
});
