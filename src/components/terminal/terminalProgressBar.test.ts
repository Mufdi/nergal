import { describe, expect, it } from "vitest";
import { auxTermKey } from "@/lib/shellPane";
import { paneTerminalKey, progressBarModel } from "./TerminalProgressBar";

describe("progressBarModel", () => {
  it("Normal bar", () => {
    const model = progressBarModel({ state: "normal", value: 40 });
    expect(model.width).toBe(40);
    expect(model.ariaNow).toBe(40);
    expect(model.className).toContain("bg-primary");
  });

  it("Error and paused colors", () => {
    const error = progressBarModel({ state: "error", value: 60 });
    expect(error.width).toBe(60);
    expect(error.className).toContain("bg-destructive");

    const paused = progressBarModel({ state: "paused", value: 30 });
    expect(paused.width).toBe(30);
    expect(paused.className).toContain("bg-yellow-500");
  });

  it("Indeterminate stripe", () => {
    const model = progressBarModel({ state: "indeterminate", value: null });
    expect(model.className).toContain("nergal-progress-indeterminate");
    expect(model.ariaNow).toBeUndefined();
  });
});

describe("terminal keys", () => {
  it("an agent pane uses its session id", () => {
    expect(paneTerminalKey({ id: "p1", sessionId: "S1", size: 1 })).toBe("S1");
  });

  it("a free shell pane uses the free shell key", () => {
    expect(paneTerminalKey({ id: "p2", sessionId: null, shellId: "x9", size: 1 })).toBe("free::x9");
  });

  it("an auxiliary shell key joins session and shell with a double colon", () => {
    expect(auxTermKey("S1", "x1")).toBe("S1::x1");
  });
});
