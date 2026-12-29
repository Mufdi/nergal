// @vitest-environment happy-dom
import { waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { codes, syntaxSpans, tokenText } from "@/test/diffLookWorld";
import {
  answerDiffs,
  context,
  fileDiff,
  installMetrics,
  lineTexts,
  painted,
  renderDiff,
  renderInStore,
  SESSION,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const nonSpace = (text: string) => text.replace(/\s/g, "");

describe("syntax colours", () => {
  it("Colours in a CSS fragment", async () => {
    installMetrics();
    const lines = ["  color: red;", "}"];
    renderDiff({ filePath: "a.css", diff: fileDiff("a.css", { oldStart: 5, lines: context(lines) }) });
    await painted();
    expect(lineTexts()).toEqual(lines);

    await waitFor(() => expect(tokenText(codes()[0], "property")).toBe("color"));
    expect(lineTexts()).toEqual(lines);
  });

  it("A chunk that starts inside a comment", async () => {
    installMetrics();
    const lines = [" * Returns the id.", " */", "const id = 1;"];
    renderDiff({ filePath: "a.ts", diff: fileDiff("a.ts", { oldStart: 10, lines: context(lines) }) });
    await painted();
    expect(lineTexts()).toEqual(lines);

    await waitFor(() => expect(tokenText(codes()[2], "keyword")).toBe("const"));
    const [first, second, third] = codes();
    expect(nonSpace(tokenText(first, "comment"))).toBe(nonSpace(lines[0]));
    expect(nonSpace(tokenText(second, "comment"))).toBe(nonSpace(lines[1]));
    expect(tokenText(third, "comment")).toBe("");
    expect(lineTexts()).toEqual(lines);
  });

  it("A language without a parser", async () => {
    installMetrics();
    const sources: Record<string, string> = { "a.py": "def f():", "a.ts": "const id = 1;" };
    answerDiffs((filePath) => fileDiff(filePath, { oldStart: 1, lines: context([sources[filePath]]) }));
    const view = renderInStore(
      <>
        {Object.keys(sources).map((filePath) => (
          <div key={filePath} data-testid={filePath}>
            <DiffView filePath={filePath} sessionId={SESSION} />
          </div>
        ))}
      </>,
    );
    const python = view.getByTestId("a.py");
    const control = view.getByTestId("a.ts");
    await painted(python);
    await painted(control);
    expect(within(python).getByText("def f():")).toBeTruthy();

    // The file with a parser proves that the colouring ran before the plain one is judged.
    await waitFor(() => expect(tokenText(codes(control)[0], "keyword")).toBe("const"));
    expect(syntaxSpans(python)).toEqual([]);
    expect(lineTexts(python)).toEqual(["def f():"]);
  });
});
