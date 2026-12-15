import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { createStore } from "jotai";
import { applyAnnotationRefresh } from "@/lib/ctl/annotationRefresh";
import { applyDomainChanged } from "@/lib/ctl/domainRefreshRunner";
import { refreshPlan } from "@/lib/ctl/domainRefresh";
import {
  annotationMapAtom,
  serializeAnnotations,
  serializeSpecAnnotations,
  specAnnotationMapAtom,
  type Annotation,
} from "@/stores/annotations";

function note(id: string, origin?: string): Annotation {
  const meta = { parentTagName: "", parentIndex: 0, textOffset: 0, ...(origin ? { origin } : {}) };
  return { id, type: "comment", target: "[global]", content: id, startMeta: meta, endMeta: meta };
}

describe("annotation events", () => {
  beforeEach(() => invokeMock.mockReset());

  it("drops the annotation a ctl delete removed from the DB", () => {
    const store = createStore();
    store.set(annotationMapAtom, { S1: [note("A"), note("B"), note("typed")] });

    applyAnnotationRefresh(store, { kind: "plan", sessionId: "S1" }, [note("B")], { deletedId: "A" });

    expect(store.get(annotationMapAtom).S1.map((a) => a.id)).toEqual(["B", "typed"]);
  });

  it("refreshes only the spec key a spec event names, with no session id", () => {
    expect(refreshPlan({ domain: "annotations", spec_key: "c/p.md" })).toEqual([
      { kind: "annotations", scope: "spec", sessionId: "", cleared: false, specKey: "c/p.md", deletedId: undefined },
    ]);
  });

  it("a spec clear leaves the plan annotations and the other spec keys alone", async () => {
    const store = createStore();
    store.set(annotationMapAtom, { S1: [note("plan-note")] });
    store.set(specAnnotationMapAtom, { "c/p.md": [note("a")], "other/q.md": [note("keep")] });
    invokeMock.mockImplementation((command: string, args: { specKey?: string }) =>
      Promise.resolve(command === "get_spec_annotations" && args.specKey === "other/q.md" ? [] : []),
    );

    await applyDomainChanged(store, { domain: "annotations", spec_key: "c/p.md", cleared: true });

    expect(store.get(specAnnotationMapAtom)["c/p.md"]).toEqual([]);
    expect(store.get(specAnnotationMapAtom)["other/q.md"].map((a) => a.id)).toEqual(["keep"]);
    expect(store.get(annotationMapAtom).S1.map((a) => a.id)).toEqual(["plan-note"]);
    expect(invokeMock).toHaveBeenCalledTimes(1);
  });

  it("marks an annotation added through ctl in what Revise sends", () => {
    const list = [note("a", "agent session S2")];

    expect(serializeAnnotations(list, "plan.md")).toContain("added via nergal ctl by agent session S2");
    expect(
      serializeSpecAnnotations(list, { changeName: "c", artifactPath: "p.md", isMaster: false }),
    ).toContain("added via nergal ctl by agent session S2");
  });

  it("leaves a panel annotation unmarked", () => {
    expect(serializeAnnotations([note("a")], "plan.md")).not.toContain("nergal ctl");
  });
});
