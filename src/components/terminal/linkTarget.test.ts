import { describe, expect, it } from "vitest";
import type { LinkMatch } from "./linkDetect";
import { normalizeDetected } from "./linkTarget";

const spans = [{ row: 0, startCol: 0, endCol: 5 }];
const match = (kind: LinkMatch["kind"], text: string): LinkMatch => ({ kind, text, spans });

describe("normalizeDetected", () => {
  it("turns a file URI into a path candidate that the backend resolver must confirm", () => {
    expect(normalizeDetected(match("fileuri", "file:///work/proj/src/a%20b.ts"), false)).toEqual({
      kind: "path",
      text: "/work/proj/src/a b.ts",
      spans,
    });
  });

  it("drops a file URI on another host or with a malformed escape", () => {
    expect(normalizeDetected(match("fileuri", "file://other-host/x"), false)).toBeNull();
    expect(normalizeDetected(match("fileuri", "file:///work/a%zz.ts"), false)).toBeNull();
  });

  it("keeps urls and paths in an agent session", () => {
    const url = match("url", "https://a.test/");
    const path = match("path", "src/a.ts");
    expect(normalizeDetected(url, false)).toBe(url);
    expect(normalizeDetected(path, false)).toBe(path);
  });

  it("detects urls only in a free shell", () => {
    const url = match("url", "https://a.test/");
    expect(normalizeDetected(url, true)).toBe(url);
    expect(normalizeDetected(match("path", "src/a.ts"), true)).toBeNull();
    expect(normalizeDetected(match("fileuri", "file:///etc/passwd"), true)).toBeNull();
  });
});
