import { describe, expect, it } from "vitest";
import { fileName } from "@/lib/fileName";

describe("fileName", () => {
  it.each([
    ["src/a.ts", "a.ts"],
    ["a.ts", "a.ts"],
    ["/r/.worktrees/x/", "x/"],
    [".claude/", ".claude/"],
    ["/", "/"],
  ])("%s is shown as %s", (path, name) => expect(fileName(path)).toBe(name));
});
