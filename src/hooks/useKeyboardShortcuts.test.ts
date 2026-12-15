import { afterEach, describe, expect, it, vi } from "vitest";
import SOURCE from "./useKeyboardShortcuts.ts?raw";
import { replayTarget } from "@/lib/browser/keyIntercepts";

describe("useKeyboardShortcuts source", () => {
  it("Palette shortcut from inside the page: event targets go through elementOf", () => {
    expect(SOURCE).toContain("elementOf(");
    expect(SOURCE).not.toMatch(/e\.target as HTMLElement/);
    expect(SOURCE).not.toMatch(/rawTarget\??\.closest\(/);
    expect(SOURCE).not.toMatch(/\be\.target\)?\??\.closest\??\(/);
  });
});

describe("replayTarget", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("Replay target is the document body", () => {
    const body = { tag: "body" };
    const win = { tag: "window" };
    vi.stubGlobal("document", { body });
    vi.stubGlobal("window", win);
    expect(replayTarget()).toBe(body);
    expect(replayTarget()).not.toBe(win);
  });
});
