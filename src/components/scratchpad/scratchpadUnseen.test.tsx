// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";
import { inConflict } from "@/test/scratchpadWorld";

afterEach(() => void vi.clearAllTimers());

it("Closing the panel after the choice showed", async () => {
  const w = await inConflict();
  expect(w.hasButton("Keep mine")).toBe(true);
  expect(w.toasts()).toEqual([]);

  await w.closePanel();
  await w.tick(300);

  expect(w.toasts().join("\n")).toContain("changed on disk");
});
