// @vitest-environment happy-dom
import { act, waitFor } from "@testing-library/react";
import { Provider } from "jotai";
import { highlightTree } from "@lezer/highlight";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { codes, tokenText } from "@/test/diffLookWorld";
import { charPoint, codeCell, drag, renderRefreshable } from "@/test/diffRefreshWorld";
import {
  added,
  contentHeight,
  context,
  fileDiff,
  installMetrics,
  newFileDiff,
  numbered,
  painted,
  renderDiff,
  scrollDiff,
  separators,
  SESSION,
  tenLineChunks,
} from "@/test/diffWorld";
import { openPr } from "@/test/prDiffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

vi.mock("@lezer/highlight", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@lezer/highlight")>();
  return { ...actual, highlightTree: vi.fn(actual.highlightTree) };
});

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  vi.restoreAllMocks();
});

const FIRST = { oldStart: 1, lines: ["-const total = 1;", "+const total = 2;"] };
const second = (value: string) => ({ oldStart: 50, lines: context([`const other = ${value};`]) });
const coloured = (text: string) => tokenText(codeCell(text), "keyword");
const lastColoured = () =>
  waitFor(() => expect(tokenText(codes()[codes().length - 1], "keyword")).toBe("const"));
const ready = () => waitFor(() => expect(coloured("const total = 2;")).toBe("const"));

describe("a refresh keeps what it did not change", () => {
  it("an identical read keeps the nodes, colours and selection", async () => {
    installMetrics();
    const diff = fileDiff("a.ts", FIRST);
    const view = renderRefreshable({ diff, filePath: "a.ts" });
    await painted();
    await ready();
    const code = codeCell("const total = 2;");
    const keyword = code.querySelector("[data-syntax]");
    drag(charPoint(code, 0), charPoint(code, 5));

    await view.refreshWith(diff);

    expect(codeCell("const total = 2;").querySelector("[data-syntax]")).toBe(keyword);
    expect(window.getSelection()!.toString()).toBe("const");
  });

  it("an unchanged chunk keeps colours and marks under new line numbers", async () => {
    installMetrics();
    const view = renderRefreshable({ diff: fileDiff("a.ts", second("1"), FIRST), filePath: "a.ts" });
    await painted();
    await ready();

    await view.refreshWith(fileDiff("a.ts", second("2"), { ...FIRST, newStart: 7 }));

    const code = codeCell("const total = 2;");
    expect(tokenText(code, "keyword")).toBe("const");
    expect(code.querySelector("[data-diff-word]")?.textContent).toBe("2");
    expect(code.closest("[data-diff-row]")!.querySelector("[data-new]")!.getAttribute("data-new")).toBe("7");
  });

  it("the PR viewer keeps them too", async () => {
    installMetrics();
    const viewer = await openPr({ cached: fileDiff("a.ts", FIRST, second("1")) });
    await painted();
    await ready();

    await viewer.refresh(fileDiff("a.ts", { ...FIRST, newStart: 7 }, second("2")));

    expect(coloured("const total = 2;")).toBe("const");
  });
});

describe("a selection made before the colours", () => {
  it("holds its line until it leaves", async () => {
    installMetrics();
    renderDiff({ filePath: "a.ts", diff: fileDiff("a.ts", FIRST) });
    await painted();
    const held = codeCell("const total = 2;");
    const node = held.firstChild!;
    drag(charPoint(held, 0), charPoint(held, 5));

    await waitFor(() => expect(coloured("const total = 1;")).toBe("const"));
    expect(held.firstChild).toBe(node);
    expect(window.getSelection()!.toString()).toBe("const");

    const other = codeCell("const total = 1;");
    drag(charPoint(other, 0), charPoint(other, 5));
    await ready();
  });
});

describe("a failing highlight", () => {
  it("drops that segment only and does not try it again", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    installMetrics();
    const parsed = vi.mocked(highlightTree);
    parsed.mockClear();
    parsed.mockImplementationOnce(() => {
      throw new Error("boom");
    });
    const chunks = Array.from({ length: 6 }, (_, i) => ({
      oldStart: i * 100 + 1,
      lines: context(numbered(10, `const c${i}_`)),
    }));
    renderDiff({ filePath: "a.ts", diff: fileDiff("a.ts", ...chunks) });
    await painted();

    await waitFor(() => expect(tokenText(codes()[10], "keyword")).toBe("const"));
    expect(tokenText(codes()[0], "keyword")).toBe("");
    // Every segment asked for so far is done, so the scroll below drops none.
    await lastColoured();

    scrollDiff(900);
    await lastColoured();
    const calls = parsed.mock.calls.length;
    scrollDiff(0);
    await act(() => new Promise((resolve) => setTimeout(resolve, 100)));

    expect(tokenText(codes()[0], "keyword")).toBe("");
    expect(parsed.mock.calls.length).toBe(calls);
  });
});

describe("layout after a change", () => {
  it("mounts the top rows of another file at once", async () => {
    installMetrics({ height: 100 });
    const view = renderDiff({
      filePath: "a.ts",
      diff: (path) => (path === "a.ts" ? newFileDiff(path, numbered(40)) : fileDiff(path, ...tenLineChunks(5))),
    });
    await painted();
    scrollDiff(440);

    await act(async () => {
      view.rerender(
        <Provider store={view.store}>
          <DiffView filePath="b.ts" sessionId={SESSION} />
        </Provider>,
      );
    });

    expect(separators()[0]?.getAttribute("data-chunk")).toBe("0");
  });

  it("forgets measured heights when the character width changes", async () => {
    let charWidth = 7;
    const metrics = installMetrics();
    const { diffMetrics } = await import("@/components/diff/diffMetrics");
    vi.spyOn(diffMetrics, "charWidth").mockImplementation(() => charWidth);
    renderDiff({ sideBySide: true, diff: fileDiff("a.ts", { oldStart: 1, lines: added(["short"]) }) });
    await painted();
    const computed = contentHeight();
    const key = document.querySelector("[data-diff-item]")!.getAttribute("data-diff-item")!;
    metrics.heights.set(key, 100);
    metrics.resize();
    expect(contentHeight()).toBe("100px");

    metrics.heights.delete(key);
    charWidth = 9;
    metrics.resize();

    expect(contentHeight()).toBe(computed);
  });
});
