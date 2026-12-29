// @vitest-environment happy-dom
import { waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { pressCopyDiff } from "@/test/diffRefreshWorld";
import {
  added,
  context,
  fileDiff,
  installMetrics,
  lineTexts,
  numbered,
  painted,
  press,
  scrollDiff,
  scroller,
  separators,
  tenLineChunks,
  type ChunkText,
} from "@/test/diffWorld";
import { chunkCounter, openPr, shownFile } from "@/test/prDiffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

afterEach(() => {
  vi.restoreAllMocks();
});

const shortChunk = (name: string, oldStart = 1): ChunkText => ({
  oldStart,
  lines: [`-${name} old`, `+${name} new`],
});

const hidden = () => separators().map((el) => /lines? hidden/.test(el.textContent!));

const ctrlRight = () => press("ArrowRight", { ctrlKey: true });
const ctrlLeft = () => press("ArrowLeft", { ctrlKey: true });

describe("PR Diff view", () => {
  it("The PR view centres the chunk", async () => {
    installMetrics({ height: 720 });
    await openPr({ diff: fileDiff("a.ts", ...tenLineChunks(20)) });
    await painted();

    for (let i = 0; i < 4; i++) press("KeyJ");

    expect(chunkCounter()).toBe("5/20");
    expect(
      separators()
        .filter((el) => el.getAttribute("data-active") === "true")
        .map((el) => el.getAttribute("data-chunk")),
    ).toEqual(["4"]);
    expect(scroller()!.scrollTop).toBe(486);
  });

  it("Copy diff in the PR viewer", async () => {
    installMetrics();
    const other = fileDiff("a.ts", shortChunk("alpha"));
    const shown = fileDiff("b.ts", shortChunk("beta"));
    await openPr({ diff: other + shown });
    ctrlRight();
    await shownFile(12, "b.ts");

    const written = (await pressCopyDiff()) as { text: string }[];

    expect(written).toHaveLength(1);
    expect(written[0].text.startsWith("diff --git a/b.ts b/b.ts")).toBe(true);
    expect(written[0].text).toContain("+beta new");
    expect(written[0].text).not.toContain("a.ts");
    expect(written[0].text).not.toContain("alpha");
  });

  it("Copy diff covers a quoted file name", async () => {
    installMetrics();
    const quoted = `${[
      'diff --git "a/caf\\303\\251.ts" "b/caf\\303\\251.ts"',
      '--- "a/caf\\303\\251.ts"',
      '+++ "b/caf\\303\\251.ts"',
      "@@ -1,1 +1,1 @@",
      "-third old",
      "+third new",
    ].join("\n")}\n`;
    const diff = fileDiff("a.ts", shortChunk("first"), shortChunk("second", 20)) + quoted;
    await openPr({ diff });
    await painted();
    expect(chunkCounter()).toBe("1/3");

    press("KeyJ");
    press("KeyJ");
    press("Space");

    expect(hidden()).toEqual([false, false, true]);
    expect(lineTexts()).toEqual(["first old", "first new", "second old", "second new"]);
    expect(await pressCopyDiff()).toEqual([{ text: diff }]);
  });

  it("Another pull request starts fresh", async () => {
    installMetrics({ height: 720 });
    const first = tenLineChunks(20);
    const second = first.map((chunk) => ({
      ...chunk,
      lines: chunk.lines.map((line) => `${line} of 15`),
    }));
    const viewer = await openPr({
      diff: fileDiff("a.ts", ...first),
      others: { 15: fileDiff("a.ts", ...second) },
    });
    await painted();
    press("Space");
    expect(separators()[0].textContent).toContain("10 lines hidden");
    scrollDiff(1000);

    await viewer.showPr(15);
    await shownFile(15, "a.ts");

    await waitFor(() => expect(scroller()!.scrollTop).toBe(0));
    expect(separators()[0].getAttribute("data-chunk")).toBe("0");
    expect(separators()[0].textContent).not.toContain("hidden");
    expect(lineTexts()).toContain("c1 new of 15");
  });

  it("Collapsed chunks survive a file round trip", async () => {
    installMetrics();
    const lines = context(numbered(3, "kept"));
    const beta = fileDiff("b.ts", shortChunk("beta"));
    const viewer = await openPr({
      cached: fileDiff("a.ts", { oldStart: 1, lines }) + beta,
    });
    await painted();
    press("Space");
    expect(separators()[0].textContent).toContain("3 lines hidden");

    ctrlRight();
    await shownFile(12, "b.ts");
    await viewer.refresh(
      fileDiff("a.ts", { oldStart: 1, lines: [...lines, ...added(["fresh"])] }) +
        fileDiff("b.ts", shortChunk("later")),
    );
    await waitFor(() => expect(lineTexts()).toContain("later new"));
    ctrlLeft();
    await shownFile(12, "a.ts");

    expect(hidden()).toEqual([true]);
    expect(separators()[0].textContent).toContain("4 lines hidden");
    expect(lineTexts()).toEqual([]);
  });
});
