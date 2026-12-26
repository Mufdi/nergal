import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const ROOT = path.resolve(__dirname);
const HAND_WRITTEN_LEADER = /Ctrl\+Space|keys=["'{]+ctrl\+space/;
// These warn about the physical chord the operating system takes, whatever the leader is bound to.
const PLATFORM_NOTES = [/macOS may reserve Ctrl\+Space/, /CJK IMEs often reserve Ctrl\+Space/];
const COMMENT_LINE = /^\s*(\/\/|\/\*|\*|\{\/\*)/;

function offendingLines(): string[] {
  return readdirSync(ROOT, { recursive: true, encoding: "utf8" })
    .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file))
    .flatMap((file) =>
      readFileSync(path.join(ROOT, file), "utf8")
        .split("\n")
        .map((line, i) => ({ line, at: `${file}:${i + 1}` }))
        .filter(({ line }) => HAND_WRITTEN_LEADER.test(line))
        .filter(({ line }) => !COMMENT_LINE.test(line) && !PLATFORM_NOTES.some((note) => note.test(line)))
        .map(({ at }) => at),
    )
    .sort();
}

describe("leader hints", () => {
  it("are never written by hand in a component", () => {
    expect(offendingLines()).toEqual([]);
  });
});
