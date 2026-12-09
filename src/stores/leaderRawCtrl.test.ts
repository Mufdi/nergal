import { describe, it, expect } from "vitest";
import { resolveContinuation } from "@/stores/leader";

const LEADER_BINDING = { ctrl: true, shift: false, alt: false, code: "Space" };

function key(overrides: Partial<{ code: string; ctrlKey: boolean; shiftKey: boolean; altKey: boolean }>) {
  return { code: "", ctrlKey: false, shiftKey: false, altKey: false, ...overrides };
}

describe("leader raw passthrough with Ctrl still held", () => {
  it("bare Period resolves to raw", () => {
    expect(resolveContinuation(key({ code: "Period" }), LEADER_BINDING, [])).toEqual({ kind: "raw" });
  });

  it("Ctrl+Period resolves to raw", () => {
    expect(resolveContinuation(key({ code: "Period", ctrlKey: true }), LEADER_BINDING, [])).toEqual({ kind: "raw" });
  });

  it("Alt+Period is not raw", () => {
    expect(resolveContinuation(key({ code: "Period", altKey: true }), LEADER_BINDING, [])).not.toEqual({ kind: "raw" });
  });

  it("Shift+Period is not raw", () => {
    expect(resolveContinuation(key({ code: "Period", shiftKey: true }), LEADER_BINDING, [])).not.toEqual({ kind: "raw" });
  });

  it("Ctrl+Shift+Period is not raw", () => {
    expect(
      resolveContinuation(key({ code: "Period", ctrlKey: true, shiftKey: true }), LEADER_BINDING, []),
    ).not.toEqual({ kind: "raw" });
  });
});
