import { describe, expect, it, vi } from "vitest";
import { applyPanelRequest, type PanelRef } from "./panelRequests";

function fakePanel(collapsed: boolean) {
  let state = collapsed;
  const panel: PanelRef & { focus: ReturnType<typeof vi.fn> } = {
    isCollapsed: vi.fn(() => state),
    collapse: vi.fn(() => {
      state = true;
    }),
    expand: vi.fn(() => {
      state = false;
    }),
    focus: vi.fn(),
  };
  return panel;
}

describe("applyPanelRequest", () => {
  it("collapses an open panel through the panel reference", () => {
    const panel = fakePanel(false);

    applyPanelRequest(panel, "collapsed");

    expect(panel.collapse).toHaveBeenCalledTimes(1);
    expect(panel.expand).not.toHaveBeenCalled();
  });

  it("expands a collapsed panel through the panel reference", () => {
    const panel = fakePanel(true);

    applyPanelRequest(panel, "open");

    expect(panel.expand).toHaveBeenCalledTimes(1);
    expect(panel.collapse).not.toHaveBeenCalled();
  });

  it("calls nothing when the panel is already in the requested state", () => {
    const open = fakePanel(false);
    const collapsed = fakePanel(true);

    applyPanelRequest(open, "open");
    applyPanelRequest(collapsed, "collapsed");

    for (const panel of [open, collapsed]) {
      expect(panel.collapse).not.toHaveBeenCalled();
      expect(panel.expand).not.toHaveBeenCalled();
    }
  });

  it("two requests in the same tick change the state once", () => {
    const panel = fakePanel(false);

    applyPanelRequest(panel, "collapsed");
    applyPanelRequest(panel, "collapsed");

    expect(panel.collapse).toHaveBeenCalledTimes(1);
  });

  it("never moves the focus", () => {
    const panel = fakePanel(false);

    applyPanelRequest(panel, "collapsed");
    applyPanelRequest(panel, "open");

    expect(panel.focus).not.toHaveBeenCalled();
  });

  it("reports whether it acted and tolerates a missing panel reference", () => {
    expect(applyPanelRequest(fakePanel(false), "collapsed")).toBe(true);
    expect(applyPanelRequest(fakePanel(true), "collapsed")).toBe(false);
    expect(applyPanelRequest(null, "open")).toBe(false);
  });
});
