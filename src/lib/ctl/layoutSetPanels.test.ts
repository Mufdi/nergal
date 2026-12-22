import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(() => Promise.resolve(undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({
  sileo: { action: vi.fn(() => "toast-1"), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() },
}));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => true,
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { appStore } from "@/stores/jotaiStore";
import { ctlHandlers } from "@/lib/ctl/handlers";
import { rightCollapsedAtom, sidebarCollapsedAtom } from "@/stores/layout";
import { focusZoneAtom } from "@/stores/shortcuts";
import { registerPanels, type PanelRef } from "@/components/layout/panelRequests";

type Mirror = typeof sidebarCollapsedAtom;

function panel(mirror: Mirror, mirrorDelayMs: number | null) {
  const calls: string[] = [];
  const ref: PanelRef = {
    isCollapsed: () => appStore.get(mirror),
    collapse: () => {
      calls.push("collapse");
      if (mirrorDelayMs !== null) setTimeout(() => appStore.set(mirror, true), mirrorDelayMs);
    },
    expand: () => {
      calls.push("expand");
      if (mirrorDelayMs !== null) setTimeout(() => appStore.set(mirror, false), mirrorDelayMs);
    },
  };
  return { ref, calls };
}

describe("layout.set sidebar and right_panel", () => {
  let unregister = () => {};

  beforeEach(() => {
    vi.useFakeTimers();
    appStore.set(sidebarCollapsedAtom, true);
    appStore.set(rightCollapsedAtom, false);
  });

  afterEach(() => {
    unregister();
    vi.useRealTimers();
  });

  it("Sidebar opens", async () => {
    const sidebar = panel(sidebarCollapsedAtom, 100);
    const right = panel(rightCollapsedAtom, 100);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });

    const pending = ctlHandlers["layout.set"]({ sidebar: "open" });
    await vi.advanceTimersByTimeAsync(200);

    expect(sidebar.calls).toEqual(["expand"]);
    expect(await pending).toMatchObject({ applied: true, sidebar: { collapsed: false } });
    expect(await ctlHandlers["layout.get"]({})).toMatchObject({ sidebar: { collapsed: false } });
  });

  it("Idempotent layout set", async () => {
    const sidebar = panel(sidebarCollapsedAtom, 100);
    const right = panel(rightCollapsedAtom, 100);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });

    const pending = ctlHandlers["layout.set"]({ sidebar: "collapsed" });
    await vi.advanceTimersByTimeAsync(200);

    expect(sidebar.calls).toEqual([]);
    expect(await pending).toMatchObject({ applied: true, sidebar: { collapsed: true } });
    expect(appStore.get(sidebarCollapsedAtom)).toBe(true);
  });

  it("Panel request uses the real control", async () => {
    const sidebar = panel(sidebarCollapsedAtom, 100);
    const right = panel(rightCollapsedAtom, 100);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });
    appStore.set(focusZoneAtom, "terminal");

    const pending = ctlHandlers["layout.set"]({ right_panel: "collapsed" });
    await vi.advanceTimersByTimeAsync(200);

    expect(right.calls).toEqual(["collapse"]);
    expect(await pending).toMatchObject({ applied: true, right_panel: { collapsed: true } });
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(await ctlHandlers["layout.get"]({})).toMatchObject({ right_panel: { collapsed: true } });
  });

  it("Two layout calls in a row", async () => {
    appStore.set(sidebarCollapsedAtom, false);
    const sidebar = panel(sidebarCollapsedAtom, 50);
    const right = panel(rightCollapsedAtom, 50);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });

    const first = ctlHandlers["layout.set"]({ sidebar: "collapsed" });
    const second = ctlHandlers["layout.set"]({ sidebar: "collapsed" });
    await vi.advanceTimersByTimeAsync(200);
    await first;

    expect(await second).toMatchObject({ applied: true, sidebar: { collapsed: true } });
    expect(await ctlHandlers["layout.get"]({})).toMatchObject({ sidebar: { collapsed: true } });
  });

  it("reports applied false when the window does not follow within 500 ms", async () => {
    const sidebar = panel(sidebarCollapsedAtom, null);
    const right = panel(rightCollapsedAtom, null);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });

    const pending = ctlHandlers["layout.set"]({ sidebar: "open" });
    await vi.advanceTimersByTimeAsync(499);
    let settled = false;
    void Promise.resolve(pending).then(() => {
      settled = true;
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(settled).toBe(false);
    await vi.advanceTimersByTimeAsync(10);

    expect(await pending).toMatchObject({ applied: false, sidebar: { collapsed: true } });
  });

  it("two calls in a row each end in the state they asked for", async () => {
    const sidebar = panel(sidebarCollapsedAtom, 50);
    const right = panel(rightCollapsedAtom, 50);
    unregister = registerPanels({ sidebar: sidebar.ref, right: right.ref });

    const first = ctlHandlers["layout.set"]({ sidebar: "open" });
    await vi.advanceTimersByTimeAsync(100);
    const second = ctlHandlers["layout.set"]({ sidebar: "collapsed" });
    await vi.advanceTimersByTimeAsync(100);

    expect(await first).toMatchObject({ sidebar: { collapsed: false } });
    expect(await second).toMatchObject({ applied: true, sidebar: { collapsed: true } });
    expect(sidebar.calls).toEqual(["expand", "collapse"]);
  });
});
