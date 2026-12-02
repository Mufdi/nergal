import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
const invokeMock = vi.hoisted(() => vi.fn());
const terminalMock = vi.hoisted(() => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));
const capacityMock = vi.hoisted(() => ({ value: 3 }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/components/terminal/terminalService", () => terminalMock);
vi.mock("@/components/terminal/paneRoom", () => ({
  measurePaneCapacity: () => capacityMock.value,
}));

import type { PaneLayout } from "@/lib/paneLayout";
import { appStore } from "./jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom, type FocusZone } from "./shortcuts";
import { paneLayoutAtom, sessionTabIdsAtom } from "./workspace";
import { terminalFullscreenAtom } from "./layout";
import { conflictsZenOpenAtom } from "./conflict";
import { zenModeAtom, prZenAtom, type PrZenTarget } from "./zenMode";
import { activePanelViewAtom, expandRightPanelAtom } from "./rightPanel";
import { toggleRightPanelAtom } from "./shortcuts";

function layout(ids: (string | null)[], focusedIndex = 0): PaneLayout {
  return {
    panes: ids.map((sessionId, i) => ({ id: `pane-${i}`, sessionId, size: 100 / ids.length })),
    focusedIndex,
    nextPaneId: ids.length,
  };
}

function entry(id: string) {
  const found = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(found, `shortcut ${id} is in the registry`).toBeDefined();
  return found!;
}

function press(id: string) {
  entry(id).handler();
}

function stubDocument(visibleZones: FocusZone[]) {
  const element = {
    focus: vi.fn(),
    blur: vi.fn(),
    contains: vi.fn((_node: unknown) => false),
    querySelector: () => null,
    querySelectorAll: () => [],
    removeAttribute: vi.fn(),
    setAttribute: vi.fn(),
  };
  vi.stubGlobal("document", {
    activeElement: null,
    dispatchEvent: vi.fn(),
    querySelector: (selector: string) =>
      visibleZones.some((z) => selector === `[data-focus-zone='${z}']`) ? element : null,
    querySelectorAll: () => [],
  });
  return element;
}

const sessionsOf = () => appStore.get(paneLayoutAtom).panes.map((p) => p.sessionId);
const focusedIndex = () => appStore.get(paneLayoutAtom).focusedIndex;

beforeEach(() => {
  Object.values(sileoMock).forEach((fn) => fn.mockClear());
  Object.values(terminalMock).forEach((fn) => "mockClear" in fn && fn.mockClear());
  invokeMock.mockReset();
  capacityMock.value = 3;
  appStore.set(paneLayoutAtom, layout([null]));
  appStore.set(sessionTabIdsAtom, []);
  appStore.set(focusZoneAtom, "terminal");
  stubDocument(["sidebar", "terminal", "panel"]);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("pane shortcut registry", () => {
  const expected = [
    { id: "open-tab-in-pane", keys: "leader i", label: "Open Next Tab in New Pane" },
    { id: "close-pane", keys: "leader u", label: "Close Pane" },
    { id: "focus-pane-left", keys: "leader arrowleft", label: "Focus Pane Left" },
    { id: "focus-pane-right", keys: "leader arrowright", label: "Focus Pane Right" },
  ];

  it.each(expected)("registers $id on $keys in the session group", ({ id, keys, label }) => {
    const found = entry(id);
    expect(found.keys).toBe(keys);
    expect(found.group).toBe("session");
    expect(found.label).toBe(label);
  });

  it.each(expected)("gives $keys to no other entry", ({ id, keys }) => {
    const owners = appStore
      .get(shortcutRegistryAtom)
      .filter((a) => a.keys.toLowerCase() === keys)
      .map((a) => a.id);
    expect(owners).toEqual([id]);
  });
});

describe("Alt+Left and Alt+Right", () => {
  it("walks to the next pane inside the terminal zone", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 0));

    press("focus-right");

    expect(focusedIndex()).toBe(1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("walks to the previous pane inside the terminal zone", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 2));

    press("focus-left");

    expect(focusedIndex()).toBe(1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("leaves the zone at the last pane and keeps the pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));

    press("focus-right");

    expect(appStore.get(focusZoneAtom)).toBe("panel");
    expect(focusedIndex()).toBe(1);
  });

  it("leaves the zone at the first pane and keeps the pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("focus-left");

    expect(appStore.get(focusZoneAtom)).toBe("sidebar");
    expect(focusedIndex()).toBe(0);
  });

  it("keeps the focused pane when entering the terminal zone", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));
    appStore.set(focusZoneAtom, "sidebar");

    press("focus-right");

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(focusedIndex()).toBe(1);
  });

  it("cycles zones as before with one pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));

    press("focus-right");

    expect(appStore.get(focusZoneAtom)).toBe("panel");
  });
});

describe("leader arrows", () => {
  it("focuses the next pane from another zone and moves the zone to terminal", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));
    appStore.set(focusZoneAtom, "panel");

    press("focus-pane-right");

    expect(focusedIndex()).toBe(1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(terminalMock.focusActive).toHaveBeenCalled();
  });

  it("focuses the previous pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 2));
    appStore.set(focusZoneAtom, "sidebar");

    press("focus-pane-left");

    expect(focusedIndex()).toBe(1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("changes nothing at the first pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("focus-pane-left");

    expect(focusedIndex()).toBe(0);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("does not wrap at the last pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 1));

    press("focus-pane-right");

    expect(focusedIndex()).toBe(1);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });
});

describe("leader i", () => {
  it("opens the next tab in a new pane", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);
    appStore.set(paneLayoutAtom, layout(["s1"]));

    press("open-tab-in-pane");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(1);
  });

  it("wraps around the tabs", () => {
    capacityMock.value = 2;
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);
    appStore.set(paneLayoutAtom, layout(["s3"]));

    press("open-tab-in-pane");

    expect(sessionsOf()).toEqual(["s3", "s1"]);
  });

  it("shows an info toast when every tab is in a pane", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("open-tab-in-pane");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(sileoMock.info).toHaveBeenCalledWith(
      expect.objectContaining({ title: "No other open tab to show in a new pane" }),
    );
  });
});

describe("leader u", () => {
  it("closes the focused pane and keeps its session as a tab", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3"]);
    appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 1));

    press("close-pane");

    expect(sessionsOf()).toEqual(["s1", "s3"]);
    expect(focusedIndex()).toBe(0);
    expect(appStore.get(sessionTabIdsAtom)).toEqual(["s1", "s2", "s3"]);
    expect(invokeMock).not.toHaveBeenCalledWith("kill_session_pty", expect.anything());
  });

  it("does not close the only pane", () => {
    appStore.set(paneLayoutAtom, layout(["s1"]));

    press("close-pane");

    expect(sessionsOf()).toEqual(["s1"]);
  });
});

describe("Ctrl+Tab with two or more panes", () => {
  it("skips sessions in other panes", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3", "s4"]);
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("next-tab");
    expect(sessionsOf()).toEqual(["s3", "s2"]);

    press("next-tab");
    expect(sessionsOf()).toEqual(["s4", "s2"]);
    expect(focusedIndex()).toBe(0);
  });

  it("changes nothing when every tab is in a pane", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2"]);
    appStore.set(paneLayoutAtom, layout(["s1", "s2"], 0));

    press("next-tab");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
    expect(focusedIndex()).toBe(0);
  });

  it("cycles backwards over the same rule", () => {
    appStore.set(sessionTabIdsAtom, ["s1", "s2", "s3", "s4"]);
    appStore.set(paneLayoutAtom, layout(["s3", "s2"], 0));

    press("prev-tab");

    expect(sessionsOf()).toEqual(["s1", "s2"]);
  });
});

describe("focus-panel (Ctrl+{)", () => {
  const initialZen = appStore.get(zenModeAtom);

  afterEach(() => {
    appStore.set(terminalFullscreenAtom, false);
    appStore.set(zenModeAtom, initialZen);
    appStore.set(conflictsZenOpenAtom, false);
    appStore.set(prZenAtom, null);
  });

  it.each<FocusZone>(["terminal", "sidebar"])(
    "focuses the open panel from the %s zone and keeps the focused pane",
    (zone) => {
      appStore.set(paneLayoutAtom, layout(["s1", "s2", "s3"], 1));
      appStore.set(focusZoneAtom, zone);
      const panel = stubDocument(["sidebar", "terminal", "panel"]);

      press("focus-panel");

      expect(appStore.get(focusZoneAtom)).toBe("panel");
      expect(panel.focus).toHaveBeenCalledTimes(1);
      expect(focusedIndex()).toBe(1);
    },
  );

  it("does not open a closed panel", () => {
    const panel = stubDocument(["sidebar", "terminal"]);
    const expand = appStore.get(expandRightPanelAtom);
    const toggle = appStore.get(toggleRightPanelAtom);
    const view = appStore.get(activePanelViewAtom);

    press("focus-panel");

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(panel.focus).not.toHaveBeenCalled();
    expect(terminalMock.focusActive).not.toHaveBeenCalled();
    expect(appStore.get(expandRightPanelAtom)).toBe(expand);
    expect(appStore.get(toggleRightPanelAtom)).toBe(toggle);
    expect(appStore.get(activePanelViewAtom)).toBe(view);
  });

  const covered: { name: string; cover: () => void }[] = [
    { name: "terminal fullscreen", cover: () => appStore.set(terminalFullscreenAtom, true) },
    { name: "zen mode", cover: () => appStore.set(zenModeAtom, { ...initialZen, open: true }) },
    { name: "conflicts zen", cover: () => appStore.set(conflictsZenOpenAtom, true) },
    {
      name: "pr zen",
      cover: () => appStore.set(prZenAtom, { number: 1 } as unknown as PrZenTarget),
    },
  ];

  it.each(covered)("changes nothing while $name covers the panel", ({ cover }) => {
    const panel = stubDocument(["sidebar", "terminal", "panel"]);
    cover();

    press("focus-panel");

    expect(appStore.get(focusZoneAtom)).toBe("terminal");
    expect(panel.focus).not.toHaveBeenCalled();
  });

  it("changes nothing when DOM focus is already inside the panel", () => {
    const panel = stubDocument(["sidebar", "terminal", "panel"]);
    const inside = { closest: (sel: string) => (sel.includes("'panel'") ? panel : null) };
    vi.stubGlobal("document", { ...document, activeElement: inside });
    panel.contains.mockImplementation((node: unknown) => node === inside);
    appStore.set(focusZoneAtom, "panel");

    press("focus-panel");

    expect(panel.focus).not.toHaveBeenCalled();
    expect(panel.setAttribute).not.toHaveBeenCalled();
    expect(panel.removeAttribute).not.toHaveBeenCalled();
  });

  it("refocuses the panel when the stored zone is panel but DOM focus is outside every zone", () => {
    const panel = stubDocument(["sidebar", "terminal", "panel"]);
    vi.stubGlobal("document", { ...document, activeElement: { closest: () => null } });
    appStore.set(focusZoneAtom, "panel");

    press("focus-panel");

    expect(panel.focus).toHaveBeenCalledTimes(1);
  });
});
