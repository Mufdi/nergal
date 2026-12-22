import { describe, expect, it } from "vitest";
import { CONFIRM_BODY_CLASS } from "./confirmBodyClass";

const tokens = CONFIRM_BODY_CLASS.split(/\s+/).filter(Boolean);

describe("The dialog opens with no ring on its body", () => {
  it("rings the body on any focus, so a programmatic focus shows it", () => {
    for (const token of ["outline-none", "focus:ring-2", "focus:ring-inset", "focus:ring-ring"]) {
      expect(tokens, `missing ${token}`).toContain(token);
    }
  });

  it("has no focus-visible token", () => {
    expect(tokens.filter((t) => t.startsWith("focus-visible:"))).toEqual([]);
  });

  it("keeps the layout tokens", () => {
    for (const token of [
      "max-h-[50vh]",
      "overflow-y-auto",
      "rounded-sm",
      "text-[12px]",
      "leading-relaxed",
      "text-muted-foreground",
    ]) {
      expect(tokens, `missing ${token}`).toContain(token);
    }
  });
});
