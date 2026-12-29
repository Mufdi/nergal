// @vitest-environment happy-dom
import { screen } from "@testing-library/react";
import { createStore } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { ZenMode } from "@/components/zen/ZenMode";
import { openZenModeAtom } from "@/stores/zenMode";
import {
  charPoint,
  codeCell,
  copySelection,
  copySide,
  dispatchCopy,
  drag,
  endOf,
  pressCopyDiff,
  startOf,
} from "@/test/diffRefreshWorld";
import {
  answerDiffs,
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
  renderInStore,
  rows,
  scrollDiff,
  separators,
  SESSION,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  vi.restoreAllMocks();
});

/// Puts the start of the selection while its row is mounted, then scrolls away from it.
function startThenScroll(text: string, top: number) {
  const anchor = startOf(text);
  drag(anchor, anchor);
  scrollDiff(top);
  expect(anchor.node.isConnected, "the row of the selection start stays mounted").toBe(true);
  return anchor;
}

describe("copy gives code only", () => {
  it("A selection across changed lines", async () => {
    installMetrics();
    renderDiff({
      diff: fileDiff(PATH, {
        oldStart: 1,
        lines: [" const a = 1;", "-const b = 2;", "+const b = 3;"],
      }),
    });
    await painted();

    drag(charPoint(codeCell("const a = 1;"), 6), charPoint(codeCell("const b = 3;"), 7));

    expect(copySelection()).toBe("a = 1;\nconst b = 2;\nconst b");
  });

  it("A selection longer than the view", async () => {
    installMetrics({ height: 720 });
    renderDiff({ diff: newFileDiff(PATH, numbered(20_000)) });
    await painted();
    const anchor = startThenScroll("line 5", 28 + 2999 * 18 - 360);

    drag(anchor, endOf("line 3000"));

    const copied = copySelection()?.split("\n");
    expect(copied).toHaveLength(2996);
    expect(copied).toEqual(numbered(3000).slice(4));
  });

  it("A collapsed chunk inside a selection", async () => {
    installMetrics();
    renderDiff({
      diff: fileDiff(
        PATH,
        ...["a", "b", "c"].map((line, i) => ({ oldStart: i * 100 + 1, lines: context([line]) })),
      ),
    });
    await screen.findByText("1/3");
    press("KeyJ");
    press("Space");
    expect(lineTexts()).toEqual(["a", "c"]);

    drag(startOf("a"), endOf("c"));

    expect(copySelection()).toBe("a\nc");
  });
});

describe("who answers a copy", () => {
  it("Only the view that answers the keys answers a copy", async () => {
    installMetrics();
    answerDiffs(fileDiff(PATH, { oldStart: 1, lines: context(["shared line"]) }));
    const store = createStore();
    store.set(openZenModeAtom, { filePath: PATH, sessionId: SESSION, files: [PATH] });
    renderInStore(
      <>
        <div data-testid="panel">
          <DiffView filePath={PATH} sessionId={SESSION} />
        </div>
        <ZenMode />
      </>,
      store,
    );
    const panel = screen.getByTestId("panel");
    const full = screen.getByRole("dialog", { name: "Git full diff review" });
    await painted(panel);
    await painted(full);
    const selectLine = (root: HTMLElement) => {
      const code = codeCell("shared line", undefined, root);
      drag(charPoint(code, 0), charPoint(code, 11));
    };

    selectLine(panel);
    expect(dispatchCopy()).toEqual({ text: undefined, prevented: false });

    selectLine(full);
    expect(dispatchCopy()).toEqual({ text: "shared line", prevented: true });
  });
});

describe("ends and side of a selection", () => {
  it("Split copies one side", async () => {
    installMetrics();
    renderDiff({
      sideBySide: true,
      diff: fileDiff(PATH, { oldStart: 1, lines: [" x", "-old value", "+new", "+extra line"] }),
    });
    await painted();
    const copied = (from: ReturnType<typeof startOf>, to: ReturnType<typeof startOf>) => {
      drag(from, to);
      return [copySelection(), copySide()];
    };

    expect(copied(startOf("x", "old"), endOf("new", "new"))).toEqual(["x\nold value", "old"]);
    expect(copied(startOf("x", "old"), endOf("extra line", "new"))).toEqual([
      "x\nold value",
      "old",
    ]);
    expect(copied(startOf("x", "new"), endOf("extra line", "new"))).toEqual([
      "x\nnew\nextra line",
      "new",
    ]);
    expect(copied(endOf("new", "new"), startOf("x", "old"))).toEqual(["x\nnew", "new"]);
  });

  it("A drag from the separator copies the new side", async () => {
    installMetrics();
    renderDiff({
      sideBySide: true,
      diff: fileDiff(PATH, { oldStart: 1, lines: [" x", "-old value", "+new"] }),
    });
    await painted();
    const pair = codeCell("new", "new").closest<HTMLElement>("[data-diff-row]")!;

    drag({ node: separators()[0], offset: 0 }, { node: pair, offset: pair.childNodes.length });

    expect(copySelection()).toBe("x\nnew");
    expect(copySide()).toBe("new");
  });

  it("A selection that ends outside the code", async () => {
    installMetrics({ height: 720 });
    renderDiff({
      diff: fileDiff(
        PATH,
        { oldStart: 1, lines: context(numbered(3000)) },
        { oldStart: 4001, lines: context(["tail"]) },
      ),
    });
    await painted();
    const anchor = startThenScroll("line 5", 28 + 3000 * 18 - 360);
    const expected = numbered(3000).slice(4);

    const second = separators().find((el) => el.getAttribute("data-chunk") === "1");
    expect(second, "mounted second separator").toBeDefined();
    drag(anchor, { node: second!, offset: 0 });
    expect(copySelection()?.split("\n")).toEqual(expected);

    drag(anchor, { node: document.body, offset: document.body.childNodes.length });
    expect(copySelection()?.split("\n")).toEqual([...expected, "tail"]);
  });
});

describe("Copy diff and the shown text", () => {
  it("Copy diff in the diff panel", async () => {
    installMetrics();
    const diff = newFileDiff(PATH, numbered(20_000));
    renderDiff({ diff });
    await painted();
    press("Space");
    expect(lineTexts()).toEqual([]);

    expect(await pressCopyDiff()).toEqual([{ text: diff }]);
  });

  it("CRLF, renames and very long lines", async () => {
    installMetrics();
    const long = "x".repeat(100_000);
    renderDiff({
      filePath: "new.ts",
      diff: `${[
        "diff --git a/old.ts b/new.ts",
        "similarity index 50%",
        "rename from old.ts",
        "rename to new.ts",
        "--- a/old.ts",
        "+++ b/new.ts",
        "@@ -0,0 +1,2 @@",
        "+a\r",
        `+${long}`,
      ].join("\n")}\n`,
    });
    await painted();

    expect(document.body.textContent).toContain("old.ts → new.ts");
    drag(startOf("a"), endOf("a"));
    expect(copySelection()).toBe("a");
    expect(rows().filter((row) => row.getAttribute("data-diff-row") === "line")).toHaveLength(2);
    expect(codeCell(long).children).toHaveLength(0);
  });
});
