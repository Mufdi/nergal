import { describe, expect, it } from "vitest";
import { fullscreenPaneModes } from "./paneFullscreen";

const panes = (n: number) => Array.from({ length: n }, (_, i) => ({ id: `pane-${i}` }));

describe("fullscreenPaneModes", () => {
  it("leaves every pane in the normal layout when not fullscreen", () => {
    expect(fullscreenPaneModes(panes(3), 1, false).map((p) => p.mode)).toEqual(["normal", "normal", "normal"]);
  });

  it("keeps a single pane unchanged in fullscreen", () => {
    expect(fullscreenPaneModes(panes(1), 0, true)).toEqual([{ id: "pane-0", mode: "normal" }]);
  });

  it("shows only the focused pane in fullscreen with two panes", () => {
    expect(fullscreenPaneModes(panes(2), 1, true)).toEqual([
      { id: "pane-0", mode: "hidden" },
      { id: "pane-1", mode: "shown" },
    ]);
  });

  it("shows only the focused pane in fullscreen with three panes", () => {
    expect(fullscreenPaneModes(panes(3), 0, true).map((p) => p.mode)).toEqual(["shown", "hidden", "hidden"]);
  });

  it("returns every pane so hidden ones stay mounted and their terminals alive", () => {
    expect(fullscreenPaneModes(panes(3), 2, true).map((p) => p.id)).toEqual(["pane-0", "pane-1", "pane-2"]);
  });

  it("follows the focus when it moves during fullscreen", () => {
    const before = fullscreenPaneModes(panes(3), 0, true);
    const after = fullscreenPaneModes(panes(3), 2, true);
    expect(before.find((p) => p.mode === "shown")?.id).toBe("pane-0");
    expect(after.find((p) => p.mode === "shown")?.id).toBe("pane-2");
  });

  it("brings every pane back when fullscreen ends", () => {
    expect(fullscreenPaneModes(panes(2), 1, false).every((p) => p.mode === "normal")).toBe(true);
  });
});
