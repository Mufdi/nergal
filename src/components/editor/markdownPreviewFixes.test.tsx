// @vitest-environment happy-dom
import { createPreviewWorld, FIVE_LINES, type PreviewWorld } from "@/test/markdownPreviewHarness";
import { screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { runAgentInitiated } from "@/stores/shortcuts";
import { fake } from "@/test/fakeFileBackend";

const TOO_SLOW = "This file would take too long to preview.";
const FAILED = "This file could not be previewed.";
const LOG_LINE = "2026-01-01 10:00:00 INFO worker started job 1234 for queue mail with retry 3\n";

let w: PreviewWorld;

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  w = createPreviewWorld();
});

afterEach(() => {
  vi.useRealTimers();
});

async function preview(text: string, path = "docs/a.md") {
  await w.open(path, text);
  await w.select("Preview");
}

const editorFocused = () => w.view().dom.contains(document.activeElement);
const headings = (level: number) => screen.queryAllByRole("heading", { level }).map((h) => h.textContent);

describe("Render cost limit", () => {
  const log = (chars: number) =>
    `range [0, 100) accepted\n${LOG_LINE.repeat(Math.ceil(chars / LOG_LINE.length))}`.slice(0, chars);

  it("A long run without a blank line is not rendered", async () => {
    await preview(`# Log\n\n${log(60_000)}`);

    expect(screen.queryByText(TOO_SLOW)).not.toBeNull();
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("Several runs add up", async () => {
    await preview(`# Log\n\n${Array(5).fill(log(25_000)).join("\n\n")}`);

    expect(screen.queryByText(TOO_SLOW)).not.toBeNull();
  });

  it("A long run without an open bracket is rendered", async () => {
    await preview(`# Log\n\n${LOG_LINE.repeat(1_000)}`);

    expect(w.heading("Log")).not.toBeNull();
  }, 30_000);

  it("A long README and a changelog are rendered", async () => {
    const section = "## Section\n\nSome **bold** text with a [link](https://example.com).\n\n- item one\n- item two\n\n";
    const release = "## 1.2.3\n\n### Fixed\n\n" + "- A fix in the worker queue for mail delivery and retries\n".repeat(20) + "\n";

    await preview(`# Readme\n\n${section.repeat(200)}`);
    expect(w.heading("Readme")).not.toBeNull();

    await preview(`# Changelog\n\n${release.repeat(60)}`, "CHANGELOG.md");
    expect(w.heading("Changelog")).not.toBeNull();
  }, 30_000);

  it.each(["```", "~~~~"])("A big fenced log is rendered: %s", async (fence) => {
    await preview(`# Log\n\n${fence}text\n${log(120_000)}\n${fence}\n`);

    expect(screen.queryByText(TOO_SLOW)).toBeNull();
    expect(w.heading("Log")).not.toBeNull();
  }, 30_000);
});

describe("Preview content nits", () => {
  it.each([
    ["a BOM", "\uFEFF---\ntitle: A\n---\n# B\n"],
    ["trailing spaces", "--- \ntitle: A\n---\t \n# B\n"],
  ])("Frontmatter with a BOM or trailing spaces shows as a code block: %s", async (_name, text) => {
    await preview(text);

    expect(headings(1)).toEqual(["B"]);
    expect(headings(2)).toEqual([]);
  });

  it("A render error shows a notice and Source still works", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    await preview(`${">".repeat(20_000)} deep\n`);

    expect(screen.queryByText(FAILED)).not.toBeNull();

    await w.select("Source");

    expect(w.editorVisible()).toBe(true);
    expect(screen.queryByText(FAILED)).toBeNull();
  }, 30_000);

  it("A .markdown file has markdown highlighting", async () => {
    await w.open("docs/x.markdown", "# Title");

    expect(w.view().dom.querySelectorAll(".cm-line span").length).toBeGreaterThan(0);
  });
});

describe("Focus after a line open", () => {
  it("A line open that leaves Preview focuses the editor", async () => {
    fake.disk.set(fake.key(w.sessionId, "docs/a.md"), FIVE_LINES);
    await w.openAtLine("docs/a.md", 3);
    await w.select("Preview");
    await w.run(() => w.panel().querySelector<HTMLElement>("[data-scrollable]")!.focus());

    await w.openAtLine("docs/a.md", 3);

    expect(editorFocused()).toBe(true);
  });

  it("An agent line open does not take the focus", async () => {
    fake.disk.set(fake.key(w.sessionId, "docs/a.md"), FIVE_LINES);
    await w.openAtLine("docs/a.md", 3);
    await w.select("Preview");
    await w.run(() => w.terminalInput().focus());

    await runAgentInitiated(() => w.openAtLine("docs/a.md", 3));

    expect(w.pressed("Source")).toBe("true");
    expect(document.activeElement).toBe(w.terminalInput());
  });
});
