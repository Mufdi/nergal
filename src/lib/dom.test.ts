import { describe, expect, it } from "vitest";
import { elementOf } from "./dom";

describe("elementOf", () => {
  it("returns null for a window", () => {
    const windowLike = { window: {}, document: { nodeType: 9 } };
    expect(elementOf(windowLike)).toBeNull();
  });

  it("returns null for a document", () => {
    expect(elementOf({ nodeType: 9 })).toBeNull();
  });

  it("returns null for null", () => {
    expect(elementOf(null)).toBeNull();
  });

  it("returns an element-like object unchanged", () => {
    const el = { nodeType: 1, closest: () => null };
    expect(elementOf(el)).toBe(el);
  });
});
