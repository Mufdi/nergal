import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import { refreshPlan } from "@/lib/ctl/domainRefresh";
import { applyDomainChanged } from "@/lib/ctl/domainRefreshRunner";
import { linearIssuesAtom } from "@/stores/linear";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("refreshPlan for the integration domains", () => {
  it("Pinning shows in the panel", () => {
    expect(refreshPlan({ domain: "vault-pins", session_id: "S1" })).toEqual([
      { kind: "vault-pins", sessionId: "S1" },
    ]);
  });

  it("refreshes vault pins without a session when the event names none", () => {
    expect(refreshPlan({ domain: "vault-pins" })).toEqual([{ kind: "vault-pins" }]);
  });

  it("maps linear to one mirror refresh regardless of session", () => {
    expect(refreshPlan({ domain: "linear" })).toEqual([{ kind: "linear" }]);
    expect(refreshPlan({ domain: "linear", session_id: "S1" })).toEqual([{ kind: "linear" }]);
  });

  it("maps scratchpad to one tab reload", () => {
    expect(refreshPlan({ domain: "scratchpad" })).toEqual([{ kind: "scratchpad" }]);
  });

  it("still ignores a domain it does not know", () => {
    expect(refreshPlan({ domain: "nope", session_id: "S1" })).toEqual([]);
  });
});

describe("applyDomainChanged for the integration domains", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("a linear event re-reads the mirror", async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === "linear_read_issues") return [{ id: "i1", identifier: "FRI-1" }];
      return [];
    });
    const store = createStore();

    await applyDomainChanged(store, { domain: "linear" });
    await flush();

    expect(invokeMock).toHaveBeenCalledWith("linear_read_issues", {});
    expect(store.get(linearIssuesAtom)).toEqual([{ id: "i1", identifier: "FRI-1" }]);
  });

  it("a scratchpad event reloads the tab list", async () => {
    invokeMock.mockResolvedValue([{ tab_id: "t1" }]);
    const store = createStore();

    await applyDomainChanged(store, { domain: "scratchpad" });
    await flush();

    expect(invokeMock).toHaveBeenCalledWith("scratchpad_list_tabs");
  });

  it("a vault-pins event re-reads the pins of the session", async () => {
    invokeMock.mockResolvedValue([]);
    const store = createStore();

    await applyDomainChanged(store, { domain: "vault-pins", session_id: "S1" });
    await flush();

    expect(invokeMock).toHaveBeenCalledWith("list_pinned_notes", { sessionId: "S1" });
  });
});
