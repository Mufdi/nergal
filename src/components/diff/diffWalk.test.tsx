// @vitest-environment happy-dom
import { act, fireEvent, render } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffPath } from "@/components/diff/DiffHeader";
import { DiffView } from "@/components/plan/DiffView";
import { copySelection, drag, endOf, renderRefreshable, startOf } from "@/test/diffRefreshWorld";
import {
  context,
  fileDiff,
  installMetrics,
  numbered,
  painted,
  press,
  renderDiff,
  scrollDiff,
  scroller,
  SESSION,
} from "@/test/diffWorld";
import { openPr, shownFile } from "@/test/prDiffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  vi.restoreAllMocks();
});

const oneChunk = (path: string, lines = numbered(3)) => fileDiff(path, { oldStart: 1, lines: context(lines) });

describe("horizontal scroll", () => {
  it("starts at the line starts for another file and stays on a refresh", async () => {
    installMetrics();
    const view = renderDiff({ filePath: "a.ts", diff: (path) => oneChunk(path) });
    await painted();
    scroller()!.scrollLeft = 300;

    await act(async () => {
      view.rerender(
        <Provider store={view.store}>
          <DiffView filePath="b.ts" sessionId={SESSION} />
        </Provider>,
      );
    });

    expect(scroller()!.scrollLeft).toBe(0);
  });

  it("stays on a refresh of the same file", async () => {
    installMetrics();
    const view = renderRefreshable({ diff: oneChunk("a.ts"), filePath: "a.ts" });
    await painted();
    scroller()!.scrollLeft = 300;

    await view.refreshWith(oneChunk("a.ts", numbered(4)));

    expect(scroller()!.scrollLeft).toBe(300);
  });

  it("starts at the line starts for another file of a pull request", async () => {
    installMetrics();
    await openPr({ diff: oneChunk("a.ts") + oneChunk("b.ts") });
    await painted();
    scroller()!.scrollLeft = 300;

    press("ArrowRight", { ctrlKey: true });
    await shownFile(12, "b.ts");

    expect(scroller()!.scrollLeft).toBe(0);
  });
});

describe("a selection end outside the list", () => {
  const long = fileDiff("a.ts", { oldStart: 1, lines: context(numbered(3000)) });
  const after = () => ({ node: document.body, offset: document.body.childNodes.length });
  const before = () => ({ node: document.body, offset: 0 });
  const copied = () => copySelection()!.split("\n");
  // The separator is 28 px and a row 18 px, in a view 720 px high.
  const lines = (from: number, to: number) => numbered(3000).slice(from - 1, to);

  it("counts as the last row on screen when it lies after the list", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();

    drag(startOf("line 1"), after());

    expect(copied()).toEqual(lines(1, 39));
  });

  it("follows the view at the time of the copy", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();
    drag(startOf("line 1"), after());

    scrollDiff(28 + 100 * 18);

    expect(copied()).toEqual(lines(1, 140));
  });

  it("counts as the first row on screen when it lies before the list", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();
    scrollDiff(28 + 100 * 18);

    drag(endOf("line 120"), before());

    expect(copied()).toEqual(lines(101, 120));
  });

  const focusInRow = () => {
    const node = window.getSelection()!.focusNode!;
    return (node instanceof Element ? node : node.parentElement!).closest("[data-diff-code]");
  };

  // The highlight is the selection, so a drag has to leave its end on a row that shows.
  it("keeps the end of a drag on the last row on screen", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();

    drag(startOf("line 1"), after());

    expect(focusInRow()?.textContent).toBe("line 39");
    scrollDiff(28 + 100 * 18);
    expect(focusInRow()?.textContent).toBe("line 140");

    fireEvent.mouseUp(document.body);
    scrollDiff(28 + 200 * 18);
    expect(focusInRow()?.textContent).toBe("line 140");
    expect(copied()).toEqual(lines(1, 140));
  });

  it("leaves a selection made without a drag where it is", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();
    const start = startOf("line 1");

    act(() => {
      window.getSelection()!.setBaseAndExtent(start.node, 0, document.body, document.body.childNodes.length);
      document.dispatchEvent(new Event("selectionchange"));
    });

    expect(window.getSelection()!.focusNode).toBe(document.body);
    expect(copied()).toEqual(lines(1, 39));
  });

  it("is the whole file when the selection encloses the list", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: long });
    await painted();

    drag(before(), after());

    expect(copied()).toEqual(lines(1, 3000));
  });
});

describe("the path in a header", () => {
  it("cuts the folders before the old name, and the old name before the new one", () => {
    const { container } = render(<DiffPath path="src/lib/new.ts" renamedFrom="src/old/before.ts" />);

    expect(container.textContent).toBe("src/old/before.ts → src/lib/new.ts");
    const folders = [...container.querySelectorAll("[data-diff-folder]")];
    expect(folders.map((folder) => folder.textContent)).toEqual(["src/old/", "src/lib/"]);
    // A folder takes no width of its own and only fills what the names leave.
    for (const folder of folders) expect([...folder.classList]).toEqual(expect.arrayContaining(["w-0", "grow", "truncate"]));
    const [oldName, newName] = [...container.querySelectorAll("[data-diff-name]")];
    expect(oldName.textContent).toBe("before.ts");
    expect([...oldName.classList]).toEqual(expect.arrayContaining(["shrink-[100]", "truncate"]));
    expect(newName.textContent).toBe("new.ts");
    expect([...newName.classList]).toContain("truncate");
    expect([...newName.classList]).not.toContain("shrink-0");
  });

  it("keeps the start of the old name when there is no room", () => {
    const { container } = render(<DiffPath path="src/a-much-longer-name.md" renamedFrom="src/proposal.md" />);
    const [oldName, newName] = [...container.querySelectorAll<HTMLElement>("[data-diff-name]")];

    expect(oldName.style.minWidth).toBe("6ch");
    expect(newName.style.minWidth).toBe("");
  });

  it("asks no more room than a short old name has", () => {
    const { container } = render(<DiffPath path="b.ts" renamedFrom="a.c" />);

    expect(container.querySelector<HTMLElement>("[data-diff-name]")!.style.minWidth).toBe("3ch");
  });
});
