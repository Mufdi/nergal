import { describe, expect, it } from "vitest";
import { matchesSearch } from "@/lib/trackerSearch";

describe("tracker search", () => {
  it("Words match in any order without accents", () => {
    expect(matchesSearch("panel busqueda", "FRI-1", "Búsqueda en el panel")).toBe(true);
    expect(matchesSearch("panel busqueda", "FRI-2", "Panel de tasks")).toBe(false);
    expect(matchesSearch("BÚSQUEDA", "FRI-1", "busqueda")).toBe(true);
    expect(matchesSearch("fri-3", "FRI-3", "Freeze")).toBe(true);
    expect(matchesSearch("fri-3", "FRI-1", "Búsqueda en el panel")).toBe(false);
    expect(matchesSearch("   ", "FRI-2", "Panel de tasks")).toBe(true);
  });
});
