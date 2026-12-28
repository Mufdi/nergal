// @vitest-environment happy-dom
import { screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  added,
  contentHeight,
  context,
  fileDiff,
  installMetrics,
  newFileDiff,
  numbered,
  painted,
  PATH,
  renderDiff,
  rows,
  scrollDiff,
  separators,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

function expectBoundedRows() {
  expect(rows().length, "mounted rows").toBeGreaterThan(0);
  expect(rows().length, "mounted rows").toBeLessThanOrEqual(160);
}

describe("diff model", () => {
  it("Missing final newline", async () => {
    installMetrics();
    const marker = "\\ No newline at end of file";
    renderDiff({
      sideBySide: true,
      diff: fileDiff(PATH, { oldStart: 1, lines: [" a", "-b", marker, "+c", marker] }),
    });
    await painted();

    const marked = [...document.querySelectorAll<HTMLElement>("[data-no-newline]")];
    expect(marked.map((el) => [el.getAttribute("data-diff-code"), el.textContent])).toEqual([
      ["old", "b"],
      ["new", "c"],
    ]);
    const pair = marked[0].closest<HTMLElement>("[data-diff-row]")!;
    expect(marked[1].closest("[data-diff-row]")).toBe(pair);
    expect(pair.querySelector('[data-old="2"]')).not.toBeNull();
    expect(pair.querySelector('[data-new="2"]')).not.toBeNull();
    expect(rows().map((row) => row.getAttribute("data-diff-row"))).toEqual([
      "separator",
      "line",
      "line",
    ]);
    expect(screen.getByText("+1")).toBeTruthy();
    expect(screen.getByText("-1")).toBeTruthy();
  });

  it("Separator content", async () => {
    installMetrics();
    renderDiff({
      diff: fileDiff(
        PATH,
        {
          oldStart: 1,
          lines: [...context(numbered(9, "head")), ...added(numbered(2, "head added"))],
        },
        {
          oldStart: 68,
          newStart: 70,
          heading: "export function SavedDocView({",
          lines: [...context(numbered(9, "body")), ...added(numbered(7, "body added"))],
        },
      ),
    });
    await painted();

    const [first, second] = separators();
    expect(first.textContent).toContain("Start of file");
    expect(first.textContent).not.toContain("unchanged");
    expect(second.textContent).toContain("export function SavedDocView({");
    expect(second.textContent).toContain("58 unchanged lines");
  });
});

describe("virtual rows", () => {
  it("A very large diff mounts few rows", async () => {
    installMetrics({ height: 720 });
    renderDiff({ diff: newFileDiff(PATH, numbered(20_000)) });
    await painted();

    expectBoundedRows();
    expect(contentHeight()).toBe("360028px");

    scrollDiff(180_000);
    expectBoundedRows();
    expect(contentHeight()).toBe("360028px");

    scrollDiff(360_028 - 720);
    expectBoundedRows();
    expect(contentHeight()).toBe("360028px");
    expect(document.querySelector('[data-new="20000"]')).not.toBeNull();
  });

  it("A view that grows with its content stays bounded", async () => {
    installMetrics({ height: 360_028, windowHeight: 720 });
    renderDiff({ diff: newFileDiff(PATH, numbered(20_000)) });
    await painted();

    expectBoundedRows();
  });
});
