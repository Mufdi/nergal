import { describe, expect, it } from "vitest";
import type { PrZenTarget } from "@/stores/zenMode";
import { isZenCovering } from "./zenCover";

describe("isZenCovering", () => {
  it("is false when nothing is open", () => {
    expect(isZenCovering({ open: false }, false, null)).toBe(false);
  });

  it.each<[string, { open: boolean }, boolean, PrZenTarget | null]>([
    ["zen mode", { open: true }, false, null],
    ["conflicts zen", { open: false }, true, null],
    ["pr zen", { open: false }, false, { prNumber: 1 } as PrZenTarget],
  ])("is true when %s is open", (_n, zen, conflicts, pr) => {
    expect(isZenCovering(zen, conflicts, pr)).toBe(true);
  });
});
