import { describe, expect, it } from "vitest";
import { auxTermKey } from "@/lib/shellPane";
import { paneTerminalKey, progressBarModel } from "./TerminalProgressBar";

describe("progressBarModel", () => {
  it("normal fills the percent in the primary color", () => {
    const model = progressBarModel({ state: "normal", value: 40 });
    expect(model.width).toBe(40);
    expect(model.ariaNow).toBe(40);
    expect(model.className).toContain("bg-primary");
  });

  it("error keeps the stored percent in the destructive color", () => {
    const model = progressBarModel({ state: "error", value: 60 });
    expect(model.width).toBe(60);
    expect(model.className).toContain("bg-destructive");
  });

  it("paused keeps the stored percent in the warning color", () => {
    const model = progressBarModel({ state: "paused", value: 30 });
    expect(model.width).toBe(30);
    expect(model.className).toContain("bg-yellow-500");
  });

  it("indeterminate shows the stripe and carries no aria value", () => {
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
