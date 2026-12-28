// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";

const system = vi.hoisted(() => ({
  open: vi.fn(async (_target: string) => {}),
  invoke: vi.fn(async (_cmd: string, _args?: Record<string, unknown>) => undefined),
}));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: system.open }));
vi.mock("@/lib/tauri", () => ({
  invoke: system.invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { openMarkdownHref } from "@/lib/markdown/openMarkdownHref";
import { markdownLinkClicks, previewMarkdown } from ".";
import { clickAt, cursorOnLine, live, mount } from "./harness";

const MODES = [
  ["live preview", live],
  ["source", () => [previewMarkdown()]],
] as const;

function open(doc: string, mode: (typeof MODES)[number][1]) {
  const openWikilink = vi.fn();
  const mounted = mount(doc, [mode(), markdownLinkClicks({ openHref: openMarkdownHref, openWikilink })]);
  cursorOnLine(mounted.view, mounted.view.state.doc.lines);
  const click = (needle: string, ctrlKey: boolean) =>
    clickAt(mounted.view, mounted.view.state.doc.toString().indexOf(needle) + 1, { ctrlKey });
  return { ...mounted, click };
}

const opened = () => system.open.mock.calls.map(([target]) => target);

beforeEach(() => {
  system.open.mockClear();
  system.invoke.mockClear();
});

describe("Ctrl+click opens an address", () => {
  it.each(MODES)("in %s", (_name, mode) => {
    const { click, errors } = open(
      "[site](https://x.example/a) https://y.example/b.\n" +
        "[mail](mailto:a@x.example) [call](tel:123) [note](obsidian://open?vault=V&file=Note)\nend",
      mode,
    );

    click("site", true);
    click("https://y.example", true);
    click("mail", true);
    click("call", true);
    click("note", true);

    expect(opened()).toEqual(["https://x.example/a", "https://y.example/b", "mailto:a@x.example", "tel:123"]);
    expect(system.invoke.mock.calls).toEqual([["obsidian_open_uri", { uri: "obsidian://open?vault=V&file=Note" }]]);
    expect(errors).toEqual([]);
  });
});

describe("A plain click and an unsafe address open nothing", () => {
  it.each(MODES)("in %s", (_name, mode) => {
    const { click, errors } = open(
      "[a](https://x.example) [b](javascript:alert(1)) [c](file:///etc/passwd) [d](data:text/html,x) [e](other.md)\nend",
      mode,
    );

    click("a]", false);
    click("b]", true);
    click("c]", true);
    click("d]", true);
    click("e]", true);
    expect(opened()).toEqual([]);
    expect(system.invoke).not.toHaveBeenCalled();

    // The control: without it an extension that never opens anything would pass.
    click("a]", true);
    expect(opened()).toEqual(["https://x.example"]);
    expect(errors).toEqual([]);
  });
});
