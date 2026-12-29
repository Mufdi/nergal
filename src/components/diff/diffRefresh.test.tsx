// @vitest-environment happy-dom
import { screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { deferredDiffs, renderRefreshable } from "@/test/diffRefreshWorld";
import {
  added,
  context,
  fileDiff,
  installMetrics,
  lineTexts,
  newFileDiff,
  numbered,
  painted,
  PATH,
  press,
  renderDiff,
  rows,
  scrollDiff,
  scroller,
  separators,
  type ChunkText,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const eightLines = (oldStart: number, newStart = oldStart): ChunkText => ({
  oldStart,
  newStart,
  lines: context(numbered(8, `at${oldStart}`)),
});

const span = (first: number, last: number): ChunkText => ({
  oldStart: first,
  lines: context(numbered(last - first + 1, `from${first}`)),
});

const activeFlags = () => separators().map((el) => el.getAttribute("data-active"));

const hidden = () => separators().map((el) => /\d lines? hidden/.test(el.textContent!));

function activeSeparator() {
  return separators().find((el) => el.getAttribute("data-active") === "true")!;
}

async function secondOfThreeActive() {
  installMetrics({ height: 100 });
  const view = renderRefreshable({
    diff: fileDiff(PATH, eightLines(10), eightLines(100), eightLines(200)),
  });
  await screen.findByText("1/3");
  press("KeyJ");
  expect(scroller()!.scrollTop).toBe(172);
  return view;
}

describe("refresh keeps the place", () => {
  it("Lines added above keep the top line", async () => {
    const view = await secondOfThreeActive();

    await view.refreshWith(
      fileDiff(
        PATH,
        { oldStart: 10, lines: [...added(numbered(10, "more")), ...eightLines(10).lines] },
        eightLines(100, 110),
        eightLines(200, 210),
      ),
    );

    expect(screen.getByText("2/3")).toBeTruthy();
    expect(activeSeparator().getAttribute("data-chunk")).toBe("1");
    expect(scroller()!.scrollTop).toBe(352);
  });

  it("The active chunk disappears", async () => {
    const view = await secondOfThreeActive();

    await view.refreshWith(fileDiff(PATH, eightLines(10), eightLines(200)));

    expect(screen.getByText("2/2")).toBeTruthy();
    expect(activeSeparator().textContent).toContain("Line 200");
    expect(scroller()!.scrollTop).toBe(172);
  });

  it("A collapsed chunk stays collapsed and a late answer is dropped", async () => {
    installMetrics();
    const reads = deferredDiffs();
    const answer = (second: string) =>
      fileDiff(
        PATH,
        { oldStart: 1, lines: context(["first"]) },
        { oldStart: 101, lines: context([second]) },
      );
    const view = renderRefreshable({ diff: reads.read });
    await reads.answer(0, answer("opened"));
    await screen.findByText("1/2");
    press("Space");

    await view.touchFile();
    await view.touchFile();
    await reads.answer(2, answer("latest"));
    await reads.answer(1, answer("stale"));

    expect(lineTexts()).toEqual(["latest"]);
    expect(hidden()).toEqual([true, false]);
  });

  it("The top line is deleted", async () => {
    installMetrics({ height: 100 });
    const lines = numbered(100);
    const view = renderRefreshable({ diff: newFileDiff(PATH, lines) });
    await painted();
    scrollDiff(910);

    await view.refreshWith(newFileDiff(PATH, lines.filter((line) => line !== "line 50")));

    expect(lineTexts()).not.toContain("line 50");
    expect(lineTexts()).toContain("line 51");
    expect(scroller()!.scrollTop).toBe(892);
  });

  it("A repeated top line follows its own copy", async () => {
    installMetrics({ height: 100 });
    const lines = numbered(100).map((line, i) => (i === 39 || i === 49 ? "}" : line));
    const view = renderRefreshable({ diff: newFileDiff(PATH, lines) });
    await painted();
    scrollDiff(910);

    await view.refreshWith(newFileDiff(PATH, [...numbered(10, "inserted"), ...lines]));

    expect(scroller()!.scrollTop).toBe(1090);
    expect(document.querySelector('[data-new="60"]')).not.toBeNull();
  });
});

describe("refresh keeps the chunk state", () => {
  it("Two chunks merge", async () => {
    installMetrics({ height: 100 });
    // The chunk in front makes a reset to the first chunk differ from the right mapping.
    const head: ChunkText = { oldStart: 1, lines: context(["head"]) };
    const view = renderRefreshable({ diff: fileDiff(PATH, head, span(10, 16), span(20, 26)) });
    await screen.findByText("1/3");
    press("KeyJ");
    press("Space");
    press("KeyJ");
    expect(screen.getByText("3/3")).toBeTruthy();
    const merged = numbered(17, "merged");

    await view.refreshWith(fileDiff(PATH, head, { oldStart: 10, lines: context(merged) }));

    expect(screen.getByText("2/2")).toBeTruthy();
    expect(activeSeparator().getAttribute("data-chunk")).toBe("1");
    expect(activeSeparator().textContent).not.toMatch(/lines? hidden/);
    expect(lineTexts()).toEqual(expect.arrayContaining(merged));
  });

  it("A chunk splits", async () => {
    installMetrics({ height: 100 });
    const view = renderRefreshable({ diff: fileDiff(PATH, span(10, 40)) });
    await painted();
    press("Space");
    expect(hidden()).toEqual([true]);

    await view.refreshWith(fileDiff(PATH, span(10, 16), span(34, 40)));

    expect(screen.getByText("1/2")).toBeTruthy();
    expect(hidden()).toEqual([true, true]);
    expect(activeFlags()).toEqual(["true", "false"]);
  });
});

describe("states", () => {
  it("Loading, refresh and error", async () => {
    installMetrics();
    const reads = deferredDiffs();
    const view = renderRefreshable({ diff: reads.read });
    expect(screen.getByText("Loading diff...")).toBeTruthy();

    await reads.answer(0, fileDiff(PATH, { oldStart: 1, lines: context(["kept"]) }));
    await painted();
    expect(screen.queryByText("Loading diff...")).toBeNull();

    await view.touchFile();
    expect(lineTexts()).toEqual(["kept"]);
    expect(screen.queryByText("Loading diff...")).toBeNull();

    await reads.fail(1, "boom");
    expect(screen.getByText("boom")).toBeTruthy();
    expect(rows()).toHaveLength(0);
  });

  const section = (from: string, to: string, ...headers: string[]) =>
    `${[`diff --git a/${from} b/${to}`, ...headers].join("\n")}\n`;

  it.each([
    { name: "empty diff", diff: "", message: "No changes" },
    {
      name: "new binary file",
      diff: section(
        PATH,
        PATH,
        "new file mode 100644",
        "index 0000000..1111111",
        `Binary files /dev/null and b/${PATH} differ`,
      ),
      message: "Binary file: no text diff",
    },
    {
      name: "rename with a mode change",
      diff: section(
        "old.ts",
        "new.ts",
        "old mode 100644",
        "new mode 100755",
        "similarity index 100%",
        "rename from old.ts",
        "rename to new.ts",
      ),
      message: "Renamed from old.ts to new.ts",
    },
    {
      name: "new empty file",
      diff: section(PATH, PATH, "new file mode 100644", "index 0000000..e69de29"),
      message: "Empty file added",
    },
    {
      name: "deleted empty file",
      diff: section(PATH, PATH, "deleted file mode 100644", "index e69de29..0000000"),
      message: "Empty file deleted",
    },
    {
      name: "mode change",
      diff: section(PATH, PATH, "old mode 100644", "new mode 100755"),
      message: "File mode changed",
    },
  ])("Diffs without text chunks: $name", async ({ diff, message }) => {
    renderDiff({ diff });

    expect(await screen.findByText(message)).toBeTruthy();
  });
});
