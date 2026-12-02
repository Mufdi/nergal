import { describe, expect, it } from "vitest";
import {
  freeShellKey,
  freeShellSpawnArgs,
  isOpenShellPaneKey,
  isShellAssigned,
  parseFreeShellKey,
  type ShellKeyEvent,
} from "./shellPane";

function ev(over: Partial<ShellKeyEvent>): ShellKeyEvent {
  return { key: "", code: "", altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, ...over };
}

describe("isOpenShellPaneKey", () => {
  it("matches a real Alt key with the } glyph", () => {
    expect(isOpenShellPaneKey(ev({ key: "}", altKey: true }))).toBe(true);
  });

  it("matches Alt+Shift+BracketRight by code", () => {
    expect(
      isOpenShellPaneKey(ev({ key: "]", code: "BracketRight", shiftKey: true, altKey: true })),
    ).toBe(true);
  });

  it("does not match AltGr typing of }", () => {
    expect(isOpenShellPaneKey(ev({ key: "}" }))).toBe(false);
  });

  it("does not match Ctrl+Alt reports of AltGr", () => {
    expect(isOpenShellPaneKey(ev({ key: "}", altKey: true, ctrlKey: true }))).toBe(false);
  });
});

describe("free shell keys", () => {
  it("builds the terminal key from the shell id", () => {
    expect(freeShellKey("x1")).toBe("free::x1");
  });

  it("parses a free key back to the shell id", () => {
    expect(parseFreeShellKey("free::x1")).toBe("x1");
  });

  it("returns null for a quake shell key", () => {
    expect(parseFreeShellKey("s1::shell-1")).toBeNull();
  });
});

describe("freeShellSpawnArgs", () => {
  it("pins the spawn_aux_shell arguments of a shell pane", () => {
    expect(freeShellSpawnArgs("x1", { cols: 80, rows: 24 })).toMatchObject({
      sessionId: "free",
      shellId: "x1",
      shellCwd: "~",
      cwd: null,
      command: null,
      autorun: false,
      cols: 80,
      rows: 24,
    });
  });
});

describe("isShellAssigned", () => {
  it("is true when the shell key is among the assigned keys", () => {
    expect(isShellAssigned(["s1", "free::x1"], "x1")).toBe(true);
  });

  it("is false when no pane holds the shell key", () => {
    expect(isShellAssigned(new Set(["s1", "free::x2"]), "x1")).toBe(false);
  });
});
