// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, fireEvent, render } from "@testing-library/react";
import { Provider } from "jotai";
import { describe, expect, it } from "vitest";
import { AnnotatableMarkdownView } from "@/components/plan/AnnotatableMarkdownView";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { appStore } from "@/stores/jotaiStore";

const TREE = "src/\n  components/\n    editor/\n";
const BLOCKS: [string, string][] = [
  ["a bare fence", `\`\`\`\n${TREE}\`\`\`\n`],
  ["an indented block", `text\n\n    src/\n      components/\n        editor/\n`],
  ["a fence with a language", `\`\`\`text\n${TREE}\`\`\`\n`],
];

const views = [
  ["the markdown view", (content: string) => <MarkdownView content={content} />],
  ["the annotatable view", (content: string) => <AnnotatableMarkdownView content={content} annotationMode />],
] as const;

function show(view: (content: string) => React.ReactNode, content: string) {
  return render(<Provider store={appStore}>{view(content)}</Provider>).container;
}

const INLINE_FILL = "bg-secondary";

describe.each(views)("Markdown blocks in %s", (_name, view) => {
  it.each(BLOCKS)("A code block keeps its lines: %s", (_kind, markdown) => {
    const container = show(view, markdown);
    const code = container.querySelector("pre > code")!;

    expect(code.textContent).toBe(TREE);
    expect(code.classList.contains(INLINE_FILL)).toBe(false);
    expect(container.querySelectorAll("pre")).toHaveLength(1);
  });

  it("Inline code stays inline", () => {
    const container = show(view, "run `pnpm test` now");
    const code = container.querySelector("p code")!;

    expect(code.classList.contains(INLINE_FILL)).toBe(true);
    expect(container.querySelector("pre")).toBeNull();
  });

  it("Deep headings are styled", () => {
    const container = show(view, "#### Four\n\n##### Five\n\n###### Six\n");

    for (const tag of ["h4", "h5", "h6"]) {
      expect(container.querySelector(tag)?.classList.contains("font-semibold"), tag).toBe(true);
    }
  });

  it("A list with a task item keeps its bullets", () => {
    const container = show(view, "- plain\n- [ ] task\n");
    const list = container.querySelector("ul")!;
    const [plain, task] = list.querySelectorAll("li");

    expect([...list.classList]).toEqual(expect.arrayContaining(["list-disc", "ml-4", "contains-task-list"]));
    expect(plain.classList.contains("mb-0.5")).toBe(true);
    expect([...task.classList]).toEqual(expect.arrayContaining(["mb-0.5", "task-list-item"]));
  });
});

describe("Annotations on a code block", () => {
  it("A code block without a language can be annotated", async () => {
    const container = show(views[1][1], `\`\`\`\n${TREE}\`\`\`\n`);
    const code = container.querySelector("pre > code")!;

    await act(async () => void fireEvent.click(code));

    expect(container.querySelector("[data-annotatable='code-block'] mark[data-highlight-id]")).not.toBeNull();
    expect(document.querySelector("[data-annotation-toolbar]")).not.toBeNull();
  });
});
