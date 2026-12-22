import { describe, expect, it } from "vitest";
import {
  browserChildKeyAction,
  buildIntercepts,
  type InterceptChord,
  type InterceptSource,
} from "./keyIntercepts";

const REGISTRY: InterceptSource[] = [
  { id: "leader", keys: "ctrl+space" },
  { id: "command-palette", keys: "ctrl+k" },
  { id: "browser-focus-url", keys: "ctrl+l" },
  { id: "next-tab", keys: "ctrl+tab" },
  { id: "prev-tab", keys: "ctrl+shift+tab" },
  { id: "close-tab", keys: "ctrl+w" },
  { id: "session-1", keys: "ctrl+1" },
  { id: "open-git", keys: "ctrl+shift+g" },
  { id: "revise-or-resolve", keys: "ctrl+shift+r" },
  { id: "focus-left", keys: "alt+arrowleft" },
  { id: "focus-right", keys: "alt+arrowright" },
  { id: "focus-terminal", keys: "ctrl+ñ" },
  { id: "focus-panel", keys: "ctrl+{" },
  { id: "toggle-quake", keys: "ctrl+}" },
  { id: "open-shell-pane", keys: "alt+}" },
  { id: "toggle-sidebar", keys: "ctrl+b" },
  { id: "save-file", keys: "ctrl+s" },
  { id: "fullscreen-terminal", keys: "ctrl+enter" },
];

interface Probe {
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  code: string;
}

function matching(chords: InterceptChord[], p: Probe): InterceptChord[] {
  return chords.filter(
    (c) =>
      c.ctrl === !!p.ctrl && c.shift === !!p.shift && c.alt === !!p.alt && c.code === p.code,
  );
}

function has(chords: InterceptChord[], p: Probe): boolean {
  return matching(chords, p).length > 0;
}

function kindOf(chords: InterceptChord[], p: Probe): string | undefined {
  return matching(chords, p)[0]?.kind;
}

describe("buildIntercepts", () => {
  it("Palette shortcut from inside the page: carries the leader, ctrl+k and the tab family", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(has(chords, { ctrl: true, code: "Space" })).toBe(true);
    expect(has(chords, { ctrl: true, code: "KeyK" })).toBe(true);
    expect(has(chords, { ctrl: true, code: "Tab" })).toBe(true);
    expect(has(chords, { ctrl: true, shift: true, code: "KeyG" })).toBe(true);
  });

  it("carries the four zone-focus chords", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(has(chords, { alt: true, code: "ArrowLeft" })).toBe(true);
    expect(has(chords, { alt: true, code: "ArrowRight" })).toBe(true);
    expect(has(chords, { ctrl: true, code: "Semicolon" })).toBe(true);
    expect(has(chords, { ctrl: true, code: "Quote" })).toBe(true);
  });

  it("Leader continuation after the hint appears: zone moves are kind move", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(kindOf(chords, { alt: true, code: "ArrowLeft" })).toBe("move");
    expect(kindOf(chords, { alt: true, code: "ArrowRight" })).toBe("move");
  });

  it("Page editing and rich-text chords reach the page", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(has(chords, { ctrl: true, code: "KeyB" })).toBe(false);
    expect(has(chords, { ctrl: true, code: "KeyS" })).toBe(false);
    expect(has(chords, { ctrl: true, code: "Enter" })).toBe(false);
    expect(has(chords, { ctrl: true, code: "KeyC" })).toBe(false);
  });

  it("Browser chords map to browser actions: the eight chords carry kind action", () => {
    const chords = buildIntercepts(REGISTRY, {});
    const browser: Probe[] = [
      { ctrl: true, code: "KeyT" },
      { ctrl: true, code: "KeyW" },
      { ctrl: true, code: "Tab" },
      { ctrl: true, shift: true, code: "Tab" },
      { code: "F5" },
      { ctrl: true, code: "KeyR" },
      { ctrl: true, shift: true, code: "KeyR" },
      { ctrl: true, shift: true, code: "Digit0" },
    ];
    for (const chord of browser) {
      expect(kindOf(chords, chord), JSON.stringify(chord)).toBe("action");
    }
  });

  it("assigns each chord its kind", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(kindOf(chords, { ctrl: true, code: "KeyK" })).toBe("overlay");
    expect(kindOf(chords, { ctrl: true, code: "KeyL" })).toBe("move");
    expect(kindOf(chords, { ctrl: true, code: "Digit1" })).toBe("action");
  });

  it("Chords resolved by key use the physical code", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(chords).toContainEqual(
      expect.objectContaining({ ctrl: true, shift: true, alt: false, code: "BracketRight", kind: "move" }),
    );
    expect(chords).toContainEqual(
      expect.objectContaining({ ctrl: false, shift: true, alt: true, code: "BracketRight", kind: "move" }),
    );
  });

  it("Chords resolved by key use the physical code: a rebound quake drops BracketRight", () => {
    const chords = buildIntercepts(REGISTRY, { "toggle-quake": "ctrl+shift+q" });
    expect(has(chords, { ctrl: true, shift: true, code: "KeyQ" })).toBe(true);
    expect(has(chords, { ctrl: true, shift: true, code: "BracketRight" })).toBe(false);
    expect(has(chords, { shift: true, alt: true, code: "BracketRight" })).toBe(true);
  });

  it("A rebound shortcut appears under its new chord", () => {
    const chords = buildIntercepts(REGISTRY, { "open-git": "ctrl+shift+y" });
    expect(has(chords, { ctrl: true, shift: true, code: "KeyY" })).toBe(true);
    expect(has(chords, { ctrl: true, shift: true, code: "KeyG" })).toBe(false);
  });

  it("Ctrl+Shift+R hard reloads while the page has focus: the chord appears once as action", () => {
    const chords = buildIntercepts(REGISTRY, {});
    const found = matching(chords, { ctrl: true, shift: true, code: "KeyR" });
    expect(found).toHaveLength(1);
    expect(found[0].kind).toBe("action");
  });

  it("lists a combination shared by the registry and a browser chord once", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(matching(chords, { ctrl: true, code: "KeyW" })).toHaveLength(1);
    expect(matching(chords, { ctrl: true, code: "Tab" })).toHaveLength(1);
  });
});

describe("Ctrl+Shift+0", () => {
  it("Ctrl+Shift+0 reaches the page filter as the mode toggle", () => {
    expect(browserChildKeyAction("ctrl+shift+0")).toBe("ToggleMode");
    expect(kindOf(buildIntercepts(REGISTRY, {}), { ctrl: true, shift: true, code: "Digit0" })).toBe("action");
  });

  it("Ctrl+L from inside the page", () => {
    expect(kindOf(buildIntercepts(REGISTRY, {}), { ctrl: true, code: "KeyL" })).toBe("move");
  });
});

describe("browserChildKeyAction", () => {
  it("Browser chords map to browser actions", () => {
    expect(browserChildKeyAction("ctrl+w")).toBe("CloseTab");
    expect(browserChildKeyAction("ctrl+t")).toBe("NewTab");
    expect(browserChildKeyAction("ctrl+tab")).toBe("NextTab");
    expect(browserChildKeyAction("ctrl+shift+tab")).toBe("PrevTab");
    expect(browserChildKeyAction("f5")).toBe("Reload");
    expect(browserChildKeyAction("ctrl+r")).toBe("Reload");
    expect(browserChildKeyAction("ctrl+shift+0")).toBe("ToggleMode");
  });

  it("Ctrl+Shift+R hard reloads while the page has focus", () => {
    expect(browserChildKeyAction("ctrl+shift+r")).toBe("HardReload");
  });

  it("replays a chord that is not a browser chord", () => {
    expect(browserChildKeyAction("ctrl+k")).toBe("replay");
    expect(browserChildKeyAction("ctrl+shift+g")).toBe("replay");
  });
});
