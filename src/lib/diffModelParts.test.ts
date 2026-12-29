import { expect, it } from "vitest";
import { buildDiffModel } from "@/lib/diffModel";

const part = (path: string, added: string) =>
  `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1 +1 @@\n-old\n+${added}\n`;

it.each([
  ["CR", "\r"],
  ["U+2028", "\u2028"],
  ["U+2029", "\u2029"],
])("A %s inside a changed line starts no file", (_name, separator) => {
  const first = part("a.ts", `x${separator}diff --git a/fake b/fake`);
  const second = part("b.ts", "y");

  const { sections } = buildDiffModel(first + second);

  expect(sections.map((s) => [s.ownFile, s.text])).toEqual([
    ["a.ts", first],
    ["b.ts", second],
  ]);
});
