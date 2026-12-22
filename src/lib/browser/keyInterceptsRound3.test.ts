import { describe, expect, it } from "vitest";
import { buildIntercepts, type InterceptChord, type InterceptSource } from "./keyIntercepts";

const REGISTRY: InterceptSource[] = [
  { id: "open-git", keys: "ctrl+shift+g" },
  { id: "toggle-quake", keys: "ctrl+}" },
  { id: "open-shell-pane", keys: "alt+}" },
];

function find(chords: InterceptChord[], p: { ctrl?: boolean; shift?: boolean; alt?: boolean; code: string }) {
  return chords.find(
    (c) => c.ctrl === !!p.ctrl && c.shift === !!p.shift && c.alt === !!p.alt && c.code === p.code,
  );
}

describe("Ctrl+Shift surfaces", () => {
  it("are overlay chords so the page gets focus back when the surface closes", () => {
    expect(find(buildIntercepts(REGISTRY, {}), { ctrl: true, shift: true, code: "KeyG" })?.kind).toBe("overlay");
  });

  it("a rebound surface stays overlay under its new chord", () => {
    const chords = buildIntercepts(REGISTRY, { "open-git": "ctrl+shift+y" });
    expect(find(chords, { ctrl: true, shift: true, code: "KeyY" })?.kind).toBe("overlay");
  });
});

describe("Ctrl+} on the Latin American layout", () => {
  it("matches the Backslash key that types the brace, as a move chord", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(find(chords, { ctrl: true, code: "Backslash" })?.kind).toBe("move");
    expect(find(chords, { alt: true, code: "Backslash" })?.kind).toBe("move");
    expect(find(chords, { ctrl: true, code: "Backslash" })?.key).toBe("}");
    expect(find(chords, { alt: true, code: "Backslash" })?.key).toBe("}");
    expect(find(chords, { ctrl: true, shift: true, code: "Backslash" })).toBeUndefined();
    expect(find(chords, { ctrl: true, shift: true, code: "BracketRight" })?.kind).toBe("move");
  });

  it("keeps the unkeyed chords unkeyed so only the alias depends on the typed glyph", () => {
    const chords = buildIntercepts(REGISTRY, {});
    expect(find(chords, { ctrl: true, shift: true, code: "BracketRight" })?.key).toBeUndefined();
    expect(find(chords, { ctrl: true, shift: true, code: "KeyG" })?.key).toBeUndefined();
  });

  it("a rebound quake drops both physical codes", () => {
    const chords = buildIntercepts(REGISTRY, { "toggle-quake": "ctrl+alt+q" });
    expect(find(chords, { ctrl: true, code: "Backslash" })).toBeUndefined();
    expect(find(chords, { ctrl: true, shift: true, code: "BracketRight" })).toBeUndefined();
  });

  it("is present even when the registry omits the entries", () => {
    const chords = buildIntercepts([], {});
    expect(find(chords, { ctrl: true, code: "Backslash" })?.kind).toBe("move");
  });
});
