import { describe, expect, it } from "vitest";
import { nextNavKey } from "./detailNavCursor";

const keys = ["copyid", "open", "status", "sub:a"];

describe("nextNavKey", () => {
  it("starts at the first key from no cursor, in either direction", () => {
    expect(nextNavKey(keys, null, "down")).toBe("copyid");
    expect(nextNavKey(keys, null, "up")).toBe("copyid");
  });

  it("moves down and up one key at a time", () => {
    expect(nextNavKey(keys, "open", "down")).toBe("status");
    expect(nextNavKey(keys, "status", "up")).toBe("open");
  });

  it("clamps at both ends", () => {
    expect(nextNavKey(keys, "sub:a", "down")).toBe("sub:a");
    expect(nextNavKey(keys, "copyid", "up")).toBe("copyid");
  });

  it("falls back to the first key when the cursor is no longer visible", () => {
    expect(nextNavKey(keys, "gone", "down")).toBe("copyid");
    expect(nextNavKey(keys, "gone", "up")).toBe("copyid");
  });

  it("returns null when there is nothing to navigate", () => {
    expect(nextNavKey([], null, "down")).toBeNull();
    expect(nextNavKey([], "open", "up")).toBeNull();
  });
});
