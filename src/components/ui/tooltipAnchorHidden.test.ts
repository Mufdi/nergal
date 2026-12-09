import { describe, it, expect } from "vitest";
import tooltipSrc from "@/components/ui/tooltip.tsx?raw";

describe("tooltip positioner with a hidden anchor", () => {
  it("hides the positioner when Base UI flags the anchor as hidden", () => {
    const positioner = tooltipSrc.match(/<TooltipPrimitive\.Positioner[\s\S]*?>/);
    expect(positioner).not.toBeNull();
    expect(positioner![0]).toContain("data-[anchor-hidden]:hidden");
  });
});
