import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { createStore } from "jotai";
import { applyAnnotationRefresh } from "@/lib/ctl/annotationRefresh";
import {
  annotationMapAtom,
  serializeAnnotations,
  specAnnotationMapAtom,
  type Annotation,
} from "@/stores/annotations";

function note(id: string, content = id): Annotation {
  return {
    id,
    type: "comment",
    target: "[global]",
    content,
    startMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
    endMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
  };
}

const planScope = { kind: "plan", sessionId: "S1" } as const;
const specScope = { kind: "spec", specPath: "change-a/specs/x/spec.md" } as const;

describe("applyAnnotationRefresh", () => {
  let store: ReturnType<typeof createStore>;

  beforeEach(() => {
    store = createStore();
  });

  it("An added annotation appears in the open panel", () => {
    store.set(annotationMapAtom, { S1: [note("a")] });
    applyAnnotationRefresh(store, planScope, [note("a"), note("b", "note")]);
    expect(store.get(annotationMapAtom).S1.map((a) => a.id)).toEqual(["a", "b"]);
  });

  it("keeps an in-memory annotation that is not in the fetched rows yet", () => {
    store.set(annotationMapAtom, { S1: [note("typed")] });
    applyAnnotationRefresh(store, planScope, [note("from-ctl")]);
    expect(store.get(annotationMapAtom).S1.map((a) => a.id).sort()).toEqual(["from-ctl", "typed"]);
  });

  it("merges by id without duplicating a row already in memory", () => {
    store.set(annotationMapAtom, { S1: [note("a", "old")] });
    applyAnnotationRefresh(store, planScope, [note("a", "new")]);
    expect(store.get(annotationMapAtom).S1).toHaveLength(1);
  });

  it("merges spec rows into specAnnotationMapAtom by spec key", () => {
    store.set(specAnnotationMapAtom, { [specScope.specPath]: [note("typed")] });
    applyAnnotationRefresh(store, specScope, [note("from-ctl")]);
    expect(store.get(specAnnotationMapAtom)[specScope.specPath].map((a) => a.id).sort()).toEqual([
      "from-ctl",
      "typed",
    ]);
  });

  it("A cleared annotation does not come back in Revise", () => {
    store.set(annotationMapAtom, { S1: [note("a"), note("b"), note("c")] });
    applyAnnotationRefresh(store, planScope, [], { cleared: true });
    const list = store.get(annotationMapAtom).S1;
    expect(list).toEqual([]);
    expect(serializeAnnotations(list, "plan.md")).toBe("");
  });

  it("empties a spec entry when cleared", () => {
    store.set(specAnnotationMapAtom, { [specScope.specPath]: [note("a")] });
    applyAnnotationRefresh(store, specScope, [], { cleared: true });
    expect(store.get(specAnnotationMapAtom)[specScope.specPath]).toEqual([]);
  });
});
