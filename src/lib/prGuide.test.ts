import { describe, expect, it } from "vitest";
import { parsePrDiff } from "@/lib/prDiff";
import { locateChunk } from "@/lib/prGuide";

const diff = (...chunks: string[][]) =>
  [
    "diff --git a/a.ts b/a.ts",
    "--- a/a.ts",
    "+++ b/a.ts",
    ...chunks.flatMap((lines, i) => [`@@ -${i * 10 + 1} +${i * 10 + 1} @@`, ...lines]),
  ].join("\n");

const hunks = (...chunks: string[][]) => parsePrDiff(diff(...chunks)).hunks;
const same = ["-old", "+new"];
const other = ["-x", "+y"];

describe("locateChunk", () => {
  it("finds the last chunk of an older diff that is no longer last", () => {
    const view = parsePrDiff(`${diff(other, same, ["+added"])}\n`).hunks;

    expect(locateChunk(hunks(other, same), 2, view)?.index).toBe(1);
  });

  it("takes the same position among equal chunks, else the last one", () => {
    const guide = hunks(same, other, same);

    expect(locateChunk(guide, 1, hunks(same, same))?.index).toBe(0);
    expect(locateChunk(guide, 3, hunks(same, same))?.index).toBe(1);
    expect(locateChunk(guide, 3, hunks(other, same))?.index).toBe(1);
  });
});
