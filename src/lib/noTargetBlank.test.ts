import { describe, expect, it } from "vitest";

describe("external links", () => {
  // The Tauri webview silently ignores target="_blank"; links must go through plugin-shell `open`.
  it("no component relies on target=\"_blank\"", () => {
    const modules = import.meta.glob("/src/**/*.tsx", {
      eager: true,
      query: "?raw",
      import: "default",
    }) as Record<string, string>;

    const hits = Object.entries(modules)
      .filter(([path]) => !path.endsWith(".test.tsx"))
      .flatMap(([path, source]) =>
        source
          .split("\n")
          .flatMap((line, i) => (/target=\{?\s*["'`]_blank["'`]/.test(line) ? [`${path}:${i + 1}`] : [])),
      );

    expect(hits).toEqual([]);
  });
});
