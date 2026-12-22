import { describe, it, expect } from "vitest";
import { shouldReportReady } from "@/lib/ctl/ready";

describe("shouldReportReady", () => {
  it("is false when listeners are attached but workspaces are not hydrated", () => {
    expect(shouldReportReady(true, false)).toBe(false);
  });

  it("is false when workspaces are hydrated but listeners are not attached", () => {
    expect(shouldReportReady(false, true)).toBe(false);
  });

  it("is false when neither holds", () => {
    expect(shouldReportReady(false, false)).toBe(false);
  });

  it("is true only when both hold", () => {
    expect(shouldReportReady(true, true)).toBe(true);
  });
});
