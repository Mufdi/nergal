import { describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);
const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import { setupCtlBridge } from "@/lib/ctl/bridge";
import { applyDomainChanged } from "@/lib/ctl/domainRefreshRunner";
import { gitInfoMapAtom } from "@/stores/git";
import { planStateMapAtom } from "@/stores/plan";
import { taskMapAtom } from "@/stores/tasks";
import { annotationMapAtom } from "@/stores/annotations";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("ctl:domain-changed listener", () => {
  it("Git panel follows a ctl commit", async () => {
    const store = createStore();
    const info = { branch: "nergal/x", ahead: 1 };
    invokeMock.mockReset();
    invokeMock.mockResolvedValue(info);
    await setupCtlBridge(store);

    handlers["ctl:domain-changed"]({ domain: "git", session_id: "S1" });
    await flush();

    expect(invokeMock).toHaveBeenCalledWith("get_session_git_info", { sessionId: "S1" });
    expect(store.get(gitInfoMapAtom).S1).toEqual(info);
  });

  it("the task list follows a ctl task change", async () => {
    const store = createStore();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([{ id: "t1", subject: "a" }]);

    await applyDomainChanged(store, { domain: "tasks", session_id: "S1" });

    expect(invokeMock).toHaveBeenCalledWith("get_tasks", { sessionId: "S1" });
    expect(store.get(taskMapAtom).S1).toHaveLength(1);
  });

  it("Plan panel follows a ctl plan change", async () => {
    const store = createStore();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({ path: "p.md", content: "# v2\n" });

    await applyDomainChanged(store, { domain: "plans", session_id: "S1" });

    expect(store.get(planStateMapAtom).S1.content).toBe("# v2\n");
  });

  it("A cleared annotation does not come back in Revise", async () => {
    const store = createStore();
    const meta = { parentTagName: "", parentIndex: 0, textOffset: 0 };
    store.set(annotationMapAtom, {
      S1: [{ id: "a", type: "comment", target: "[global]", content: "a", startMeta: meta, endMeta: meta }],
    });
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([]);

    await applyDomainChanged(store, { domain: "annotations", session_id: "S1", cleared: true });

    expect(store.get(annotationMapAtom).S1).toEqual([]);
  });
});
