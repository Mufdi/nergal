import { describe, expect, it } from "vitest";
import { startOverlayWatch, stepOverlayWatch } from "./overlayHold";

describe("stepOverlayWatch", () => {
  it("releases the stale focus memory when the page stays shown after the chord", () => {
    let watch = startOverlayWatch("bt-1") as ReturnType<typeof startOverlayWatch> | null;
    let released = false;
    for (let i = 0; i < 10 && watch; i += 1) {
      const step = stepOverlayWatch(watch, true);
      watch = step.watch;
      released = step.release;
    }
    expect(released).toBe(true);
    expect(watch).toBeNull();
  });

  it("keeps the memory when the surface hides the page", () => {
    const step = stepOverlayWatch(startOverlayWatch("bt-1"), false);
    expect(step).toEqual({ watch: null, release: false });
  });

  it("does nothing without a watch", () => {
    expect(stepOverlayWatch(null, true)).toEqual({ watch: null, release: false });
  });
});
