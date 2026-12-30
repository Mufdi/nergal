import { describe, expect, it } from "vitest";
import { buildDiffModel, chunkPatch } from "@/lib/diffModel";

function patches(text: string) {
  const { chunks, sections } = buildDiffModel(text);
  return chunks.map((chunk) => chunkPatch(chunk, chunks, sections));
}

describe("chunkPatch", () => {
  it("keeps the rename lines, the CR of each line and the note of a missing last line break", () => {
    const header =
      "diff --git a/old.ts b/new.ts\nsimilarity index 80%\nrename from old.ts\nrename to new.ts\n--- a/old.ts\n+++ b/new.ts\n";
    const first = "@@ -1 +1 @@\n-a\r\n+b\r\n";
    const last = "@@ -9 +9 @@\n-@@ x\n+@@ y\n\\ No newline at end of file\n";
    expect(patches(header + first + last)).toEqual([header + first, header + last]);
  });

  it("gives each half of a type change its own header", () => {
    const gone = "diff --git a/x b/x\ndeleted file mode 100644\n--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-a\n";
    const link = "diff --git a/x b/x\nnew file mode 120000\n--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+b\n";
    expect(patches(gone + link)).toEqual([gone, link]);
  });
});
