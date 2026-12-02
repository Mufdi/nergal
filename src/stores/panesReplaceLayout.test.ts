import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { replaceLayoutAction } from "./panes";
import { PANES_PANEL_KEY, rightPanelCollapsedMapAtom } from "./panelCollapse";
import { paneLayoutAtom } from "./workspace";

function layout(ids: (string | null)[]): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex: 0,
    nextPaneId: ids.length,
  };
}

beforeEach(() => {
  appStore.set(paneLayoutAtom, layout(["s1"]));
  appStore.set(rightPanelCollapsedMapAtom, {});
});

describe("replaceLayoutAction", () => {
  it("sets the layout", () => {
    const next = layout(["s1", "s2"]);
    appStore.set(replaceLayoutAction, next);
    expect(appStore.get(paneLayoutAtom)).toBe(next);
  });

  it("seeds the shared panel key when going from one pane to two", () => {
    appStore.set(rightPanelCollapsedMapAtom, { s1: false });
    appStore.set(replaceLayoutAction, layout(["s1", "s2"]));
    expect(appStore.get(rightPanelCollapsedMapAtom)[PANES_PANEL_KEY]).toBe(false);
  });
});
