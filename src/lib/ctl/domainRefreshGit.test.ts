import { describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: vi.fn(() => Promise.resolve(() => {})),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { applyDomainChanged } from "@/lib/ctl/domainRefreshRunner";
import { specAnnotationMapAtom } from "@/stores/annotations";
import { gitHeaderMapAtom, gitInfoMapAtom } from "@/stores/git";

describe("git domain refresh", () => {
  it("feeds the git panel header from the one session git info read", async () => {
    const store = createStore();
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({ branch: "nergal/x", dirty: false, ahead: 2 });

    await applyDomainChanged(store, { domain: "git", session_id: "S1" });

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(store.get(gitInfoMapAtom).S1.branch).toBe("nergal/x");
    expect(store.get(gitHeaderMapAtom).S1).toMatchObject({ branch: "nergal/x", ahead: 2 });
  });
});

describe("annotation domain refresh", () => {
  it("a plan note change does not re-read the open specs", async () => {
    const store = createStore();
    store.set(specAnnotationMapAtom, { "c/p.md": [] });
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([]);

    await applyDomainChanged(store, { domain: "annotations", session_id: "S1" });

    const commands = invokeMock.mock.calls.map((call) => call[0]);
    expect(commands).toEqual(["get_annotations"]);
  });

  it("a spec note change re-reads that spec only", async () => {
    const store = createStore();
    store.set(specAnnotationMapAtom, { "c/p.md": [], "c/q.md": [] });
    invokeMock.mockReset();
    invokeMock.mockResolvedValue([]);

    await applyDomainChanged(store, { domain: "annotations", spec_key: "c/p.md" });

    expect(invokeMock.mock.calls).toEqual([["get_spec_annotations", { specKey: "c/p.md" }]]);
  });
});
