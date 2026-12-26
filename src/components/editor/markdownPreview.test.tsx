// @vitest-environment happy-dom
import { createPreviewWorld, tick, type PreviewWorld } from "@/test/markdownPreviewHarness";
import { undo } from "@codemirror/commands";
import { screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activeTabAtom } from "@/stores/rightPanel";
import { appStore } from "@/stores/jotaiStore";
import { fake } from "@/test/fakeFileBackend";

const CHANGED = "This file changed on disk. Autosave is paused.";
const TOO_LARGE = "This file is too large to preview (over 256 KB).";

let w: PreviewWorld;

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  w = createPreviewWorld();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("Source and Preview toggle", () => {
  it("A markdown tab opens in Source", async () => {
    await w.open("docs/a.md", "# Title");

    expect(w.pressed("Source")).toBe("true");
    expect(w.pressed("Preview")).toBe("false");
    expect(w.editorVisible()).toBe(true);
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("Preview renders unsaved text", async () => {
    await w.open("docs/a.md", "# Title");

    await w.replaceText("# Changed");
    await w.select("Preview");

    expect(w.heading("Changed")).not.toBeNull();
    expect(w.editorVisible()).toBe(false);
  });

  it("Only markdown names get the toggle", async () => {
    const offered: Record<string, boolean[]> = {};
    for (const path of ["README.MARKDOWN", "src/foo.ts", "page.mdx"]) {
      await w.open(path, "x");
      offered[path] = w.hasToggle();
    }

    expect(offered).toEqual({
      "README.MARKDOWN": [true, true],
      "src/foo.ts": [false, false],
      "page.mdx": [false, false],
    });
  });
});

describe("The toggle does not affect the editor", () => {
  it("Undo and cursor survive the toggle", async () => {
    await w.open("docs/a.md", "alpha");
    const view = w.view();
    await w.run(() =>
      view.dispatch({ changes: { from: 5, insert: " beta" }, selection: { anchor: 10 }, userEvent: "input.type" }),
    );

    await w.select("Preview");
    await w.select("Source");

    expect(w.view()).toBe(view);
    expect(view.state.selection.main.head).toBe(10);
    await w.run(() => void undo(view));
    expect(view.state.doc.toString()).toBe("alpha");
  });

  it("Save works while Preview shows", async () => {
    await w.open("docs/a.md", "# Old");
    await w.replaceText("# Draft");
    await w.select("Preview");

    await w.keyDown({ key: "s", code: "KeyS", ctrlKey: true });
    await tick(5000);

    expect(fake.writes.map((write) => write.content)).toEqual(["# Draft"]);
    expect(w.pressed("Preview")).toBe("true");
  });

  it("A disk change updates Preview", async () => {
    await w.open("docs/a.md", "# Old");
    await w.select("Preview");
    expect(w.heading("Old")).not.toBeNull();

    await w.fileChanged("docs/a.md", "# New");

    expect(w.heading("New")).not.toBeNull();
    expect(w.heading("Old")).toBeNull();
  });
});

describe("Disk conflicts show in Preview", () => {
  it("A conflict is resolved from Preview", async () => {
    await w.open("docs/a.md", "# Base");
    await w.replaceText("# Mine");
    fake.disk.set(fake.key(w.sessionId, "docs/a.md"), "# Theirs");
    await tick(1000);

    await w.select("Preview");

    const notice = screen.getByText(CHANGED);
    const mine = w.heading("Mine")!;
    expect(mine).not.toBeNull();
    expect(notice.compareDocumentPosition(mine) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    await w.press("Load disk version");

    const theirs = w.heading("Theirs")!;
    expect(theirs).not.toBeNull();
    expect(screen.queryByText(CHANGED)).toBeNull();
    expect(document.activeElement?.hasAttribute("data-scrollable")).toBe(true);
    expect(document.activeElement?.contains(theirs)).toBe(true);
  });
});

describe("Preview content", () => {
  async function preview(text: string, path = "docs/a.md") {
    await w.open(path, text);
    await w.select("Preview");
  }

  const codeBlocks = () => [...w.panel().querySelectorAll("pre")].filter((pre) => !pre.closest(".cm-editor"));
  const headings = (level: number) =>
    screen.queryAllByRole("heading", { level }).map((heading) => heading.textContent);

  it("Frontmatter shows as a code block", async () => {
    await preview("---\ntitle: Alpha\n---\n# Body\n");

    expect(codeBlocks().map((pre) => pre.textContent?.trim())).toEqual(["title: Alpha"]);
    expect(headings(1)).toEqual(["Body"]);
    expect(headings(2)).toEqual([]);
  });

  it("Frontmatter cannot close its own block", async () => {
    await preview("---\nnote: a\n~~~~~\n# Inside\n---\n# Body\n");

    const blocks = codeBlocks();
    expect(blocks).toHaveLength(1);
    expect(blocks[0].textContent).toContain("~~~~~");
    expect(blocks[0].textContent).toContain("# Inside");
    expect(headings(1)).toEqual(["Body"]);
  });

  it("Images and relative links are inert", async () => {
    await preview("![logo](https://example.com/a.png) ![local](./b.png) [notes](./other.md)");
    const before = appStore.get(activeTabAtom)?.id;

    await w.run(() => screen.getByText("notes", { selector: "a" }).click());

    expect(w.panel().querySelectorAll("img:not(.cm-editor img)")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "[image: logo — click to load]" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "[image: local — click to load]" })).toBeTruthy();
    expect(fake.opened).toEqual([]);
    expect(fake.called("obsidian_open_uri")).toEqual([]);
    expect(appStore.get(activeTabAtom)?.id).toBe(before);
  });

  it("A large text is not rendered", async () => {
    const atLimit = "# Big\n\n".padEnd(262_144, "a");

    await preview(`${atLimit}a`, "docs/over.md");
    expect(screen.queryByText(TOO_LARGE)).not.toBeNull();
    expect(screen.queryByRole("heading")).toBeNull();

    await preview(atLimit, "docs/limit.md");
    expect(screen.queryByText(TOO_LARGE)).toBeNull();
    expect(w.heading("Big")).not.toBeNull();
  }, 30_000);
});
