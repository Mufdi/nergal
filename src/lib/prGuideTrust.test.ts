import { describe, expect, it } from "vitest";
import { buildDiffModel } from "@/lib/diffModel";
import { parsePrDiff } from "@/lib/prDiff";
import { buildGuide, carryReviewed, entryAt, fileStates, type Guide } from "@/lib/prGuide";

const CHUNK = "@@ -1 +1 @@\n-old\n+new\n";
const CR = "@@ -1 +1 @@\n-old\n+new\r\n";
const edited = (path: string, header = "index 1111111..2222222 100644\n", chunk = CHUNK) =>
  `diff --git a/${path} b/${path}\n${header}--- a/${path}\n+++ b/${path}\n${chunk}`;
const binary = (path: string, blob = "aaaaaaa") =>
  `diff --git a/${path} b/${path}\nnew file mode 100755\nindex 0000000..${blob}\nBinary files /dev/null and b/${path} differ\n`;
const MODE = "old mode 100644\nnew mode 100755\nindex 1111111..2222222\n";
const renamed = (from: string, to: string) =>
  `diff --git a/${from} b/${to}\nsimilarity index 90%\nrename from ${from}\nrename to ${to}\nindex 1..2 100644\n--- a/${from}\n+++ b/${to}\n${CHUNK}`;

const guideOf = (diff: string, chunks: number[] = []): Guide =>
  buildGuide(
    { head: "h", diff, sections: [{ title: "Core", explanation: "", chunks }], partly_read: [], not_read: [] },
    1,
  );

function carried(before: string, after: string, chunks: number[] = []): number[] {
  const previous = guideOf(before, chunks);
  const reviewed = new Set(previous.sections.map((_, i) => i));
  return [...carryReviewed({ ...entryAt(previous, undefined), reviewed }, guideOf(after, chunks))];
}

describe("A reviewed mark covers what the reader saw", () => {
  it.each([
    ["nothing changed", edited("a.ts"), edited("a.ts"), true],
    ["only the hashes of a text file changed", edited("a.ts"), edited("a.ts", "index 1111111..3333333 100644\n"), true],
    ["the same binary file", edited("a.ts") + binary("run.bin"), edited("a.ts") + binary("run.bin"), true],
    ["a new binary file", edited("a.ts"), edited("a.ts") + binary("run.bin"), false],
    ["another content of a binary file", edited("a.ts") + binary("run.bin"), edited("a.ts") + binary("run.bin", "bbbbbbb"), false],
    ["a binary file that is gone", edited("a.ts") + binary("run.bin"), edited("a.ts"), false],
    ["the same line endings", edited("a.sh", "", CR), edited("a.sh", "", CR), true],
    ["only a line ending changed", edited("a.sh"), edited("a.sh", "", CR), false],
    ["a file that became executable", edited("a.sh"), edited("a.sh", MODE), false],
  ])("%s", (_name, before, after, kept) => {
    expect(carried(before, after)).toEqual(kept ? [0] : []);
  });
});

describe("The section of generated files makes no false claim", () => {
  const sections = (diff: string) => guideOf(diff, [1, 2]).sections.map(({ title, files }) => [title, files]);

  it("says that only the name was looked at", () => {
    const { sections: shown } = guideOf(edited("a.ts") + edited("dist/b.js"), [1, 2]);

    expect(shown[1].explanation).toBe("Grouped by file name only. Check them too.");
  });

  it("takes a renamed file only when both names match", () => {
    expect(sections(edited("a.ts") + renamed("src/auth.ts", "vendor/auth.ts"))).toEqual([
      ["Core", ["a.ts", "vendor/auth.ts"]],
    ]);
    expect(sections(edited("a.ts") + renamed("dist/x.js", "vendor/x.js"))).toEqual([
      ["Core", ["a.ts"]],
      ["Generated and lock files", ["vendor/x.js"]],
    ]);
  });
});

describe("The state of a file is read from its header", () => {
  it.each([
    ["an edit", edited("a.ts"), []],
    ["a rename", renamed("old.ts", "new.ts"), ["renamed from old.ts"]],
    ["a mode change", edited("a.sh", MODE), ["mode 100644 → 100755"]],
    ["a new file", edited("a.ts", "new file mode 100644\n"), ["new"]],
    ["a new executable binary", binary("run.bin"), ["new, mode 100755", "binary"]],
    ["a deleted file", edited("a.ts", "deleted file mode 100644\n"), ["deleted"]],
    ["changed lines that look like a header", edited("a.ts", "", "@@ -1 +1 @@\n-old mode 1\n new file mode 1\n"), []],
  ])("%s", (_name, diff, states) => {
    expect(fileStates(buildDiffModel(diff).sections[0])).toEqual(states);
  });
});

describe("A file name that holds ` b/` is read whole", () => {
  const odd = "src/x b/vendor/y.ts";
  const header = `diff --git a/${odd} b/${odd}\n`;

  it.each([
    ["changed", `${header}--- a/${odd}\t\n+++ b/${odd}\t\n${CHUNK}`, odd],
    ["deleted", `${header}deleted file mode 100644\n--- a/${odd}\t\n+++ /dev/null\n${CHUNK}`, odd],
    ["mode only", `${header}old mode 100644\nnew mode 100755\n`, odd],
    ["binary", binary(odd), odd],
    ["renamed from it", `diff --git a/${odd} b/new.ts\nrename from ${odd}\nrename to new.ts\n`, "new.ts"],
    ["renamed to it", `diff --git a/old.ts b/${odd}\nrename from old.ts\nrename to ${odd}\n`, odd],
    ["copied to it", `diff --git a/old.ts b/${odd}\ncopy from old.ts\ncopy to ${odd}\n`, odd],
  ])("%s", (_name, diff, name) => {
    const parsed = parsePrDiff(diff);

    expect(parsed.sections.map((s) => s.ownFile)).toEqual([name]);
    expect(parsed.lines[0].content).toBe(name);
    for (const hunk of parsed.hunks) expect([hunk.filePath, hunk.ownFile]).toEqual([name, name]);
  });
});
