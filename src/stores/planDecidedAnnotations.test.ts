import { describe, it, expect, vi } from "vitest";
import { createStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return Promise.resolve(() => {});
  }),
}));

import { annotationMapAtom, type Annotation } from "@/stores/annotations";
import { planReviewStatusMapAtom } from "@/stores/plan";
import { setupHookListeners } from "@/stores/hooks";

const meta = { parentTagName: "", parentIndex: 0, textOffset: 0 };
const note: Annotation = {
  id: "a1",
  type: "comment",
  target: "step 1",
  content: "unsent note",
  startMeta: meta,
  endMeta: meta,
};

describe("plan:decided", () => {
  it("keeps the annotations the user has not sent", async () => {
    const store = createStore();
    const unlisteners: UnlistenFn[] = await setupHookListeners(store);
    store.set(planReviewStatusMapAtom, { "pd-keep": "pending_review" });
    store.set(annotationMapAtom, { "pd-keep": [note] });

    handlers["plan:decided"]({ session_id: "pd-keep", approved: true });

    expect(store.get(planReviewStatusMapAtom)["pd-keep"]).toBe("idle");
    expect(store.get(annotationMapAtom)["pd-keep"]).toEqual([note]);
    unlisteners.forEach((u) => u());
  });
});
