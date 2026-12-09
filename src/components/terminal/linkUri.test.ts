import { describe, expect, it } from "vitest";
import { parseAllowedUri } from "./linkUri";

describe("parseAllowedUri", () => {
  it.each([
    ["https://a.test", "https://a.test/"],
    ["HTTP://a.test", "http://a.test/"],
    ["mailto:me@a.test", "mailto:me@a.test"],
  ])("allows %s as web with the normalized href", (input, uri) => {
    expect(parseAllowedUri(input)).toEqual({ kind: "web", uri });
  });

  it.each(["tel:+1555", "javascript:alert(1)", "ssh://host", "vscode://file/x", "not a url"])(
    "blocks %s",
    (input) => {
      expect(parseAllowedUri(input).kind).toBe("blocked");
    },
  );

  it("decodes a file URI into its path", () => {
    expect(parseAllowedUri("file:///work/proj/src/a%20b.ts")).toEqual({
      kind: "file",
      path: "/work/proj/src/a b.ts",
    });
  });

  it("accepts localhost as the file host", () => {
    expect(parseAllowedUri("file://localhost/x")).toEqual({ kind: "file", path: "/x" });
  });

  it.each(["file://other-host/x", "file:///work/a%zz.ts"])("blocks the file URI %s", (input) => {
    expect(parseAllowedUri(input).kind).toBe("blocked");
  });
});
