// @vitest-environment happy-dom
import { waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { diffMetrics } from "@/components/diff/diffMetrics";
import { renderRefreshable } from "@/test/diffRefreshWorld";
import {
  added,
  contentHeight,
  context,
  fileDiff,
  installMetrics,
  numbered,
  painted,
  PATH,
  renderDiff,
  scrollDiff,
  scroller,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

// With 7 px characters and 3-digit line numbers: (724 / 2 - 52) / 7 gives 44 columns
// and (1424 / 2 - 52) / 7 gives 94.
const WIDTH_44 = 724;
const WIDTH_94 = 1424;

const height = async (px: number) => {
  await waitFor(() => expect(contentHeight()).toBe(`${px}px`));
};

describe("size changes keep the top line", () => {
  it("A wider split panel wraps less", async () => {
    const metrics = installMetrics({ width: WIDTH_44 });
    const long = (prefix: string) =>
      numbered(100, prefix).map((line) => line.padEnd(200, "."));
    renderDiff({
      sideBySide: true,
      diff: fileDiff(PATH, {
        oldStart: 1,
        lines: [...long("old").map((line) => `-${line}`), ...added(long("new"))],
      }),
    });
    await painted();
    await height(28 + 100 * 90);
    scrollDiff(2638);

    metrics.size.width = WIDTH_94;
    metrics.resize();

    await height(28 + 100 * 54);
    expect(scroller()!.scrollTop).toBe(1594);
    expect(document.querySelector('[data-old="30"]')).not.toBeNull();
  });

  it("A live text size change", async () => {
    installMetrics();
    const view = renderRefreshable({
      diff: fileDiff(PATH, { oldStart: 1, lines: context(numbered(100)) }),
    });
    await painted();
    await height(1828);
    scrollDiff(568);

    view.setTextScale(150);

    await height(42 + 100 * 27);
    expect(scroller()!.scrollTop).toBe(852);
    expect(document.querySelector('[data-new="31"]')).not.toBeNull();
  });

  it("Wide characters and measured rows", async () => {
    const metrics = installMetrics({ width: WIDTH_44 });
    renderDiff({
      sideBySide: true,
      diff: fileDiff(
        PATH,
        { oldStart: 1, lines: [`-${"漢".repeat(50)}`, `+${"字".repeat(50)}`] },
        { oldStart: 101, lines: context(numbered(100, "short")) },
      ),
    });
    await painted();
    await height(1910);
    scrollDiff(100);

    vi.mocked(diffMetrics.itemHeight).mockImplementation((el) =>
      el.textContent?.includes("漢") ? 100 : null,
    );
    metrics.resize();

    await height(1928);
    expect(scroller()!.scrollTop).toBe(118);
  });
});
