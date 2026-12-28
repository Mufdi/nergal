// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";
import { openNotes } from "@/test/scratchpadWorld";

afterEach(() => void vi.clearAllTimers());

it("A discarded note leaves no message", async () => {
  const w = await openNotes({ t1: "one", t2: "two" });
  await w.type(" mine");
  await w.outsideDelete("t1");
  await w.tick(1000);

  await w.press("Discard note");
  await w.tick(3000);

  expect(w.tabIds()).toEqual(["t2"]);
  expect(w.toasts()).toEqual([]);
});
