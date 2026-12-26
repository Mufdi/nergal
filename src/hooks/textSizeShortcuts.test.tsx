// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

vi.mock("@/components/terminal/terminalService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/components/terminal/terminalService")>()),
  sendSpecialKeyToActive: vi.fn(),
  focusActive: vi.fn(),
}));

import * as terminalService from "@/components/terminal/terminalService";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { runUiAction } from "@/lib/ctl/uiAction";
import { migrateKeymapOverrides } from "@/lib/keymapMigration";
import { invoke } from "@/lib/tauri";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { appStore } from "@/stores/jotaiStore";
import { terminalFullscreenAtom } from "@/stores/layout";
import { cancelLeaderPending } from "@/stores/leader";
import { quakeOpenMapAtom } from "@/stores/quake";
import { focusZoneAtom, shortcutRegistryAtom, toggleSidebarAtom, type FocusZone } from "@/stores/shortcuts";
import { panelTextScaleAtom, terminalFontSizeAtom } from "@/stores/textSize";
import { activeSessionIdAtom } from "@/stores/workspace";
import { prZenAtom, zenModeAtom } from "@/stores/zenMode";

type Chord = { key: string; code: string; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean; metaKey?: boolean };

const ctrl = (key: string, code: string, extra: Partial<Chord> = {}): Chord => ({ key, code, ctrlKey: true, ...extra });

// Real event shapes: a US and a Latin American layout type + and - on different physical keys.
const US = {
  equal: ctrl("=", "Equal"),
  plus: ctrl("+", "Equal", { shiftKey: true }),
  minus: ctrl("-", "Minus"),
  shiftMinus: ctrl("_", "Minus", { shiftKey: true }),
};
const LATAM = {
  plus: ctrl("+", "BracketRight"),
  minus: ctrl("-", "Slash"),
  shiftMinus: ctrl("_", "Slash", { shiftKey: true }),
  shiftZero: ctrl("=", "Digit0", { shiftKey: true }),
};
const NUMPAD = {
  plus: ctrl("+", "NumpadAdd"),
  minus: ctrl("-", "NumpadSubtract"),
  zero: ctrl("0", "Numpad0"),
};
const ZERO = ctrl("0", "Digit0");

const reached = vi.fn();

function mount() {
  document.body.innerHTML = `
    <div data-focus-zone="terminal"><textarea id="terminal"></textarea></div>
    <div data-focus-zone="quake"><textarea id="quake"></textarea></div>
    <div data-focus-zone="panel" data-text-scope="panel"><button id="git">Git</button></div>
    <div data-text-scope="panel"><button id="fullview">Full view</button></div>
    <div data-focus-zone="sidebar"><button id="sidebar">Sidebar</button></div>`;
  for (const el of document.querySelectorAll("textarea, button")) el.addEventListener("keydown", reached);
  renderHook(() => useKeyboardShortcuts(), {
    wrapper: ({ children }: { children: ReactNode }) => <Provider store={appStore}>{children}</Provider>,
  });
}

function focus(id: "terminal" | "quake" | "git" | "fullview" | "sidebar", zone: FocusZone) {
  document.getElementById(id)?.focus();
  appStore.set(focusZoneAtom, zone);
}

function press(chord: Chord) {
  const event = new KeyboardEvent("keydown", { ...chord, bubbles: true, cancelable: true });
  (document.activeElement ?? document.body).dispatchEvent(event);
  return event;
}

/// The command palette runs the handler with no event.
function palette(id: string) {
  const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(action, `${id} is in the registry`).toBeDefined();
  action?.handler();
}

function agent(id: string) {
  expect(() => runUiAction({ id })).not.toThrow();
}

function config(patch: Partial<ReturnType<typeof readConfig>>) {
  // The dispatcher reads the keymap from React state, so the rebind has to render first.
  act(() => appStore.set(configAtom, (cfg) => ({ ...cfg, ...patch })));
}

function readConfig() {
  return appStore.get(configAtom);
}

function sizes() {
  const cfg = readConfig();
  return { terminal: cfg.terminal_font_size ?? 13, panel: cfg.panel_text_scale ?? 100 };
}

function saves() {
  return vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "save_config").map(([, args]) => args);
}

const openFullView = () =>
  act(() =>
    appStore.set(zenModeAtom, { open: true, filePath: "a.ts", sessionId: "s1", files: ["a.ts"], currentIndex: 0, commit: null }),
  );

const initialConfig = readConfig();

beforeEach(() => {
  appStore.set(configAtom, initialConfig);
  appStore.set(configLoadedAtom, true);
  appStore.set(activeSessionIdAtom, "s1");
  appStore.set(quakeOpenMapAtom, {});
  appStore.set(terminalFullscreenAtom, false);
  appStore.set(zenModeAtom, { open: false, filePath: null, sessionId: null, files: [], currentIndex: 0, commit: null });
  appStore.set(conflictsZenOpenAtom, false);
  appStore.set(prZenAtom, null);
  appStore.set(toggleSidebarAtom, 0);
  cancelLeaderPending();
  mount();
  vi.clearAllMocks();
});

afterEach(() => {
  document.body.innerHTML = "";
});

describe("surface resolution", () => {
  it("Grow from a session terminal", () => {
    focus("terminal", "terminal");

    const event = press(US.plus);

    expect(sizes()).toEqual({ terminal: 14, panel: 100 });
    expect(event.defaultPrevented).toBe(true);
    expect(reached).not.toHaveBeenCalled();
  });

  it("Shrink from the right panel", () => {
    focus("git", "panel");

    press(US.minus);

    expect(sizes()).toEqual({ terminal: 13, panel: 90 });
  });

  it("Quake shares the terminal size", () => {
    appStore.set(quakeOpenMapAtom, { s1: true });
    focus("quake", "quake");

    press(US.plus);

    expect(sizes()).toEqual({ terminal: 14, panel: 100 });
    expect(appStore.get(terminalFontSizeAtom)).toBe(14);
  });

  it("Reset touches only the focused surface", () => {
    config({ terminal_font_size: 18, panel_text_scale: 140 });
    focus("git", "panel");

    press(ZERO);

    expect(sizes()).toEqual({ terminal: 18, panel: 100 });
  });

  it("Sidebar focus changes nothing", () => {
    focus("sidebar", "sidebar");

    press(US.plus);
    press(US.minus);
    press(ZERO);

    expect(sizes()).toEqual({ terminal: 13, panel: 100 });
    expect(saves()).toEqual([]);

    focus("terminal", "terminal");
    press(US.plus);
    expect(sizes().terminal).toBe(14);
  });

  it("An open dialog changes nothing", () => {
    focus("terminal", "terminal");
    const dialog = document.createElement("div");
    dialog.dataset.slot = "dialog-content";
    document.body.append(dialog);

    press(US.plus);

    expect(sizes()).toEqual({ terminal: 13, panel: 100 });

    dialog.remove();
    press(US.plus);
    expect(sizes().terminal).toBe(14);
  });

  it("A full view counts as the right panel", () => {
    openFullView();
    focus("fullview", "panel");

    press(US.plus);

    expect(sizes()).toEqual({ terminal: 13, panel: 110 });
  });

  it("Palette run uses the last zone", () => {
    appStore.set(focusZoneAtom, "panel");

    palette("text-size-increase");

    expect(appStore.get(panelTextScaleAtom)).toBe(110);
  });

  it("A full view opened from the terminal takes the size", () => {
    focus("terminal", "terminal");
    openFullView();

    press(US.plus);
    palette("text-size-increase");

    expect(sizes()).toEqual({ terminal: 13, panel: 120 });
  });

  it("An agent run acts on the full view", () => {
    openFullView();
    appStore.set(focusZoneAtom, "terminal");

    agent("text-size-decrease");

    expect(sizes()).toEqual({ terminal: 13, panel: 90 });
  });

  it("Quake above a full view keeps its chords", () => {
    openFullView();
    appStore.set(quakeOpenMapAtom, { s1: true });
    focus("quake", "quake");

    press(US.plus);
    palette("text-size-increase");

    expect(sizes()).toEqual({ terminal: 15, panel: 100 });
  });

  it("A fullscreen terminal keeps the chords", () => {
    appStore.set(terminalFullscreenAtom, true);
    focus("terminal", "terminal");
    openFullView();

    press(US.plus);
    agent("text-size-increase");

    expect(sizes()).toEqual({ terminal: 15, panel: 100 });
  });
});

describe("chords", () => {
  beforeEach(() => focus("terminal", "terminal"));

  it("US layout chords", () => {
    press(US.equal);
    press(US.plus);
    expect(sizes().terminal).toBe(15);

    press(US.minus);
    expect(sizes().terminal).toBe(14);
  });

  it("Latin American layout chords", () => {
    press(LATAM.plus);
    press(LATAM.plus);
    press(LATAM.minus);

    expect(sizes().terminal).toBe(14);
  });

  it("Numpad chords", () => {
    const seen = [NUMPAD.plus, NUMPAD.plus, NUMPAD.minus, NUMPAD.zero].map((chord) => {
      press(chord);
      return sizes().terminal;
    });

    expect(seen).toEqual([14, 15, 14, 13]);
  });

  it.each([
    ["US", US],
    ["Latin American", LATAM],
  ])("Undo still reaches the agent (%s layout)", (_name, layout) => {
    const event = press(layout.shiftMinus);

    expect(event.defaultPrevented).toBe(false);
    expect(reached).toHaveBeenCalledWith(event);
    expect(sizes()).toEqual({ terminal: 13, panel: 100 });

    press(layout.minus);
    expect(sizes().terminal).toBe(12);
  });

  it("Passthrough sends Ctrl minus to the agent", () => {
    press(ctrl(" ", "Space"));
    press({ key: ".", code: "Period" });
    press(US.minus);

    expect(terminalService.sendSpecialKeyToActive).toHaveBeenCalledExactlyOnceWith(
      "Minus",
      "-",
      { ctrl: true, shift: false, alt: false },
      "center",
    );
    expect(sizes()).toEqual({ terminal: 13, panel: 100 });

    press(US.minus);
    expect(sizes().terminal).toBe(12);
  });

  it("Browser toggle chord is not taken", () => {
    press(LATAM.shiftZero);

    expect(sizes()).toEqual({ terminal: 13, panel: 100 });

    press(LATAM.plus);
    expect(sizes().terminal).toBe(14);
  });

  it("Meta chords are not taken", () => {
    config({ terminal_font_size: 18 });

    press({ ...ZERO, metaKey: true });
    press({ ...US.minus, metaKey: true });

    expect(sizes().terminal).toBe(18);

    press(US.minus);
    expect(sizes().terminal).toBe(17);
  });

  it("Rebinding drops the default", () => {
    config({ keymap_overrides: { "text-size-decrease": "ctrl+alt+j" } });

    const first = press(US.minus);
    expect(first.defaultPrevented).toBe(false);
    expect(reached).toHaveBeenCalledWith(first);
    expect(sizes().terminal).toBe(13);

    press(ctrl("j", "KeyJ", { altKey: true }));
    expect(sizes().terminal).toBe(12);
  });

  it("Another binding wins on the same key", () => {
    config({ keymap_overrides: { "toggle-sidebar": "ctrl+/" } });

    press(LATAM.minus);

    expect(appStore.get(toggleSidebarAtom)).toBe(1);
    expect(sizes()).toEqual({ terminal: 13, panel: 100 });

    press(NUMPAD.minus);
    expect(sizes().terminal).toBe(12);
  });

  it("An existing Ctrl+0 binding survives", () => {
    const registry = [...appStore.get(shortcutRegistryAtom), { id: "text-size-reset", keys: "ctrl+0" }];
    const { cleaned, dropped } = migrateKeymapOverrides({ "toggle-sidebar": "ctrl+0" }, registry);
    expect(cleaned).toEqual({ "toggle-sidebar": "ctrl+0" });
    expect(dropped).toEqual([]);

    config({ keymap_overrides: cleaned, terminal_font_size: 18 });
    press(ZERO);

    expect(appStore.get(toggleSidebarAtom)).toBe(1);
    expect(sizes().terminal).toBe(18);
  });
});

describe("persistence", () => {
  it("A keyboard change survives a restart", () => {
    focus("terminal", "terminal");

    press(US.plus);

    expect(saves()).toEqual([{ config: { terminal_font_size: 14 } }]);

    const saved = (saves()[0] as { config: object }).config;
    appStore.set(configAtom, { ...initialConfig, ...saved });
    expect(appStore.get(terminalFontSizeAtom)).toBe(14);
    expect(appStore.get(panelTextScaleAtom)).toBe(100);
  });
});
