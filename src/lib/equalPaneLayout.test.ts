import { describe, expect, it } from "vitest";
import { applyEqualPaneLayout, type PaneGroupHandle } from "./equalPaneLayout";

// Mirrors react-resizable-panels 4.x: a new panel registers first and the group
// only learns it in a later layout effect, so setLayout validates against the
// old panel set and throws on a key-count mismatch.
function fakeGroup(registered: string[]) {
  const state = { registered: [...registered], applied: null as Record<string, number> | null };
  const handle: PaneGroupHandle = {
    getLayout: () => Object.fromEntries(state.registered.map((id) => [id, 100 / state.registered.length])),
    setLayout: (layout) => {
      const keys = Object.keys(layout);
      if (keys.length !== state.registered.length) {
        throw new Error(`Invalid ${state.registered.length} panel layout: ${Object.values(layout).map((v) => `${v}%`).join(", ")}`);
      }
      state.applied = layout;
      return layout;
    },
  };
  return { state, handle };
}

describe("applyEqualPaneLayout", () => {
  it("does not throw while the group still knows the old panel set (pane just opened)", () => {
    const { handle, state } = fakeGroup(["pane-0"]);
    expect(() => applyEqualPaneLayout(handle, ["pane-0", "pane-1"])).not.toThrow();
    expect(state.applied).toBeNull();
  });

  it("does not throw while the group still knows the old panel set (pane just closed)", () => {
    const { handle, state } = fakeGroup(["pane-0", "pane-1", "pane-2"]);
    expect(() => applyEqualPaneLayout(handle, ["pane-0", "pane-1"])).not.toThrow();
    expect(state.applied).toBeNull();
  });

  it("reports not applied so the caller can retry once the group registered the panels", () => {
    const { handle } = fakeGroup(["pane-0"]);
    expect(applyEqualPaneLayout(handle, ["pane-0", "pane-1"])).toBe(false);
  });

  it("applies equal widths once the registered panel set matches the pane ids", () => {
    const { handle, state } = fakeGroup(["pane-0"]);
    applyEqualPaneLayout(handle, ["pane-0", "pane-1", "pane-2"]);
    state.registered = ["pane-0", "pane-1", "pane-2"];
    expect(applyEqualPaneLayout(handle, ["pane-0", "pane-1", "pane-2"])).toBe(true);
    expect(state.applied).toEqual({ "pane-0": 100 / 3, "pane-1": 100 / 3, "pane-2": 100 / 3 });
  });

  it("treats a same-size but different panel set as not matching", () => {
    const { handle, state } = fakeGroup(["pane-0", "pane-1"]);
    expect(applyEqualPaneLayout(handle, ["pane-0", "pane-2"])).toBe(false);
    expect(state.applied).toBeNull();
  });

  it("never throws even if the group rejects the layout", () => {
    const handle: PaneGroupHandle = {
      getLayout: () => ({ "pane-0": 100 }),
      setLayout: () => {
        throw new Error("Invalid 1 panel layout: 50%, 50%");
      },
    };
    expect(() => applyEqualPaneLayout(handle, ["pane-0"])).not.toThrow();
    expect(applyEqualPaneLayout(handle, ["pane-0"])).toBe(false);
  });

  it("does nothing for an empty group", () => {
    const { handle, state } = fakeGroup([]);
    expect(applyEqualPaneLayout(handle, [])).toBe(false);
    expect(state.applied).toBeNull();
  });
});
