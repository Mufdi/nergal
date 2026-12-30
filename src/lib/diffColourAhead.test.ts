// @vitest-environment happy-dom
import { waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AHEAD_LINES, coloursOf, colourAhead } from "@/lib/diffHighlight";
import { parsePrDiff } from "@/lib/prDiff";
import { fileDiff } from "@/test/diffWorld";

const later = () => new Promise((resolve) => setTimeout(resolve, 200));

function parsed(count: number, size: number) {
  const chunks = Array.from({ length: count }, (_, i) => ({
    oldStart: 1 + i * (size + 10),
    lines: Array.from({ length: size }, (_, j) => `+const v${i}_${j} = 1;`),
  }));
  return parsePrDiff(fileDiff("a.ts", ...chunks)).hunks;
}

describe("colouring ahead", () => {
  it("colours chunks that have no mounted line", async () => {
    const hunks = parsed(3, 5);
    const release = colourAhead(hunks, 1, 1);
    await waitFor(() => {
      for (const hunk of hunks) expect(coloursOf(hunk.body[0]).length).toBeGreaterThan(0);
    });
    release();
  });

  it("stops at the line bound, in the direction of travel first", async () => {
    const size = AHEAD_LINES / 4;
    const hunks = parsed(6, size);
    const release = colourAhead(hunks, 4, -1);
    await waitFor(() => expect(coloursOf(hunks[1].body[0]).length).toBeGreaterThan(0), { timeout: 4000 });
    await later();
    expect(coloursOf(hunks[0].body[0])).toEqual([]);
    expect(coloursOf(hunks[5].body[0])).toEqual([]);
    release();
  });

  it("drops the work when the diff goes away", async () => {
    const hunks = parsed(3, 5);
    colourAhead(hunks, 0, 1)();
    await later();
    expect(coloursOf(hunks[2].body[0])).toEqual([]);
  });
});
