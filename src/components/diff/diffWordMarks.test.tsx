// @vitest-environment happy-dom
import { waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { codes, markedText } from "@/test/diffLookWorld";
import { fileDiff, installMetrics, lineTexts, painted, PATH, renderDiff } from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const long = (last: string) => `${"word ".repeat(100)}${last}`;

const PAIRS = [
  ["const total = 1;", "const total = 2;"],
  ["alpha beta", "zzz qqq"],
  [long("1"), long("2")],
];

const DIFF = fileDiff(
  PATH,
  ...PAIRS.map(([before, after], i) => ({ oldStart: i * 10 + 1, lines: [`-${before}`, `+${after}`] })),
);

describe("word marks", () => {
  it("Word marks", async () => {
    expect(long("1")).toHaveLength(501);
    installMetrics();
    for (const sideBySide of [false, true]) {
      const view = renderDiff({ diff: DIFF, sideBySide });
      await painted();
      expect(lineTexts()).toEqual(PAIRS.flat());

      await waitFor(() =>
        expect(codes().map(markedText), sideBySide ? "split" : "unified").toEqual([
          "1",
          "2",
          "",
          "",
          "",
          "",
        ]),
      );
      view.unmount();
    }
  });
});
