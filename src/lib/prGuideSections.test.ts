import { describe, expect, it } from "vitest";
import { buildDiffModel } from "@/lib/diffModel";
import { isGeneratedFile } from "@/lib/generatedFiles";
import { buildAllChanges, buildGuide, carryReviewed, entryAt, type Guide } from "@/lib/prGuide";

const file = (path: string, ...chunks: string[][]) => [
  `diff --git a/${path} b/${path}`,
  `--- a/${path}`,
  `+++ b/${path}`,
  ...chunks.flatMap((lines, i) => [`@@ -${i * 10 + 1} +${i * 10 + 1} @@`, ...lines]),
];
const diff = (...files: string[][]) => `${files.flat().join("\n")}\n`;
const guideOf = (text: string, chunks: number[], notRead: number[] = []): Guide =>
  buildGuide(
    {
      head: "a",
      diff: text,
      sections: [{ title: "Core", explanation: "", chunks }],
      partly_read: [],
      not_read: notRead,
    },
    1,
  );

describe("The sections of a guide", () => {
  it("hold every chunk exactly once, also with generated, repeated, unknown and unread numbers", () => {
    const text = diff(file("a.ts", ["+1"], ["+2"]), file("dist/x.js", ["+3"]), file("Cargo.lock", ["+4"]), file("b.ts", ["+5"]));

    for (const guide of [guideOf(text, [3, 1, 1, 9, 5, 4], [4, 5]), buildAllChanges(buildDiffModel(text))]) {
      expect([...guide.order].sort()).toEqual([1, 2, 3, 4, 5]);
      expect(guide.sections[guide.sections.length - 1]).toMatchObject({ kind: "generated", chunks: [3, 4] });
    }
  });

  it("name a file without text beside generated chunks", () => {
    const text = diff(["diff --git a/dist/logo.png b/dist/logo.png", "Binary files differ"], file("a.ts", ["+1"]), file("yarn.lock", ["+2"]));

    expect(guideOf(text, [1]).sections.map((s) => [s.title, s.files])).toEqual([
      ["Core", ["a.ts"]],
      ["Other changes", ["dist/logo.png"]],
      ["Generated and lock files", ["yarn.lock"]],
    ]);
  });
});

describe("The reviewed marks", () => {
  const reviewed = (guide: Guide) => ({ ...entryAt(guide, undefined), reviewed: new Set([0]) });

  it("do not move to a chunk that differs only at the end of the file", () => {
    const before = guideOf(diff(file("a.ts", ["-x", "+x"])), [1]);
    const after = guideOf(diff(file("a.ts", ["-x", "+x", "\\ No newline at end of file"])), [1]);

    expect([...carryReviewed(reviewed(before), before)]).toEqual([0]);
    expect([...carryReviewed(reviewed(before), after)]).toEqual([]);
  });

  it("do not move to another file or to one more equal chunk", () => {
    const before = guideOf(diff(file("a.ts", ["+x"])), [1]);

    expect(carryReviewed(reviewed(before), guideOf(diff(file("b.ts", ["+x"])), [1])).size).toBe(0);
    expect(carryReviewed(reviewed(before), guideOf(diff(file("a.ts", ["+x"], ["+x"])), [1, 2])).size).toBe(0);
  });
});

describe("isGeneratedFile", () => {
  it.each(["go.sum", "a/yarn.lock", "a.min.css", "a.js.map", "a.test.ts.snap", "x.generated.ts", "x.pb.go", "x_pb2.py", "x.g.dart", "a/__snapshots__/b", "vendor/x.go", "a/node_modules/b.js"])(
    "takes %s",
    (path) => expect(isGeneratedFile(path)).toBe(true),
  );
  it.each(["src/lock.ts", "src/dist.ts", "src/distribution/a.ts", "vendor", "src/generated.ts", "src/map.ts", "docs/my-yarn.lock"])(
    "leaves %s",
    (path) => expect(isGeneratedFile(path)).toBe(false),
  );
});
