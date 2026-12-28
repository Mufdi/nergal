// @vitest-environment happy-dom
import { createElement } from "react";
import { act, cleanup, fireEvent, render, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { openNotes, type ScratchpadWorld } from "@/test/scratchpadWorld";
import { clickAt } from "@/lib/livePreview/harness";

let cancelLeader = () => {};

// The first import of the editor trees outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/scratchpad/ScratchpadPanel");
  await import("@/components/editor/FileTabEditor");
}, 120_000);

beforeEach(() => localStorage.clear());

afterEach(() => {
  cancelLeader();
  cancelLeader = () => {};
  vi.clearAllTimers();
});

const CONSTRUCTS = [
  "# h1",
  "## h2",
  "**b** *i* ~~s~~ `c`",
  "- a",
  "1. c",
  "- [ ] t",
  "- [x] d",
  "> q",
  "",
  "---",
  "```js",
  "x",
  "```",
  "[l](https://x.example) https://y.example [[Note]] ![img](i.png)",
  "end",
].join("\n");

const line = (w: ScratchpadWorld, n: number) => w.view().contentDOM.querySelectorAll(".cm-line")[n - 1];
const firstLine = (w: ScratchpadWorld) => ({
  text: line(w, 1).textContent,
  heading: /cm-lp-h\d/.exec(line(w, 1).className)?.[0] ?? null,
});
const LIVE = { text: "T", heading: "cm-lp-h2" };
const SOURCE = { text: "## T", heading: null };

const panel = () => document.querySelector<HTMLElement>("[data-floating-panel-id='scratchpad']")!;

function modeButton(): HTMLElement {
  const found = within(panel()).queryByRole("button", { name: "Live preview" });
  expect(found, "button `Live preview` in the scratchpad panel").not.toBeNull();
  return found!;
}

const pressed = () => modeButton().getAttribute("aria-pressed");

async function clickMode(w: ScratchpadWorld) {
  const button = modeButton();
  await w.run(() => {
    // happy-dom never moves the focus on a press; a browser does unless the press is cancelled.
    if (fireEvent.mouseDown(button)) button.focus();
    fireEvent.mouseUp(button);
    fireEvent.click(button);
  });
}

/// The real shortcut dispatcher, next to the file tab `a.md` in Source.
async function withShortcuts(w: ScratchpadWorld, { fileTab = false } = {}) {
  const [{ useKeyboardShortcuts }, { FileTabEditor }, rightPanel, workspace, shortcuts, leader, { Provider, useAtomValue }] =
    await Promise.all([
      import("@/hooks/useKeyboardShortcuts"),
      import("@/components/editor/FileTabEditor"),
      import("@/stores/rightPanel"),
      import("@/stores/workspace"),
      import("@/stores/shortcuts"),
      import("@/stores/leader"),
      import("jotai"),
    ]);
  cancelLeader = leader.cancelLeaderPending;

  function FilePanel() {
    const tab = useAtomValue(rightPanel.activeTabAtom);
    if (tab?.type !== "file") return null;
    return createElement(FileTabEditor, {
      tabId: tab.id,
      filePath: tab.data?.path as string,
      sessionId: tab.data?.sessionId as string,
      gotoLine: null,
    });
  }
  function Shell() {
    useKeyboardShortcuts();
    return createElement("div", { "data-focus-zone": "panel" }, createElement(FilePanel));
  }

  const session = {
    id: "s1",
    name: "s1",
    workspace_id: "w1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle" as const,
    created_at: 0,
    updated_at: 0,
  };
  await w.run(() => {
    w.appStore.set(workspace.workspacesAtom, [
      { id: "w1", name: "proj", repo_path: "/work/proj", sessions: [session], created_at: 0, is_git: true },
    ]);
    w.appStore.set(workspace.activeSessionIdAtom, "s1");
    w.appStore.set(shortcuts.focusZoneAtom, "panel");
  });
  const { container } = render(createElement(Provider, { store: w.appStore }, createElement(Shell)));

  if (fileTab) {
    fake.disk.set(fake.key("s1", "a.md"), "# A");
    await w.run(() =>
      w.appStore.set(rightPanel.openTabAction, {
        tab: { id: "file:a.md", type: "file", label: "a.md", data: { path: "a.md", sessionId: "s1" } },
      }),
    );
    await w.tick(50);
  }

  const keyDown = (init: KeyboardEventInit) =>
    w.run(() => void fireEvent.keyDown(document.activeElement ?? document.body, init));

  return {
    fileEditor: () => container.querySelector<HTMLElement>(".cm-content")!,
    filePressed: (name: "Source" | "Preview") =>
      within(container).getByRole("button", { name }).getAttribute("aria-pressed"),
    async leaderShiftM() {
      await keyDown({ key: " ", code: "Space", ctrlKey: true });
      await keyDown({ key: "M", code: "KeyM", shiftKey: true });
      await w.tick(50);
    },
  };
}

it("A heading shows while it is typed", async () => {
  const w = await openNotes({ t1: "" });
  for (const key of "## TEXT") await w.type(key);

  expect(line(w, 1).classList).toContain("cm-lp-h2");
  expect(line(w, 1).textContent).toBe("## TEXT");
  await w.tick(300);
  expect(w.disk.get("t1")).toBe("## TEXT");
});

it("Viewing never writes", async () => {
  const w = await openNotes({ t1: CONSTRUCTS });
  expect(line(w, 1).classList).toContain("cm-lp-h1");

  for (let n = 1; n <= w.view().state.doc.lines; n += 1) await w.select(w.view().state.doc.line(n).from);
  await clickMode(w);
  await clickMode(w);
  await w.tick(1000);
  const shown = w.text();
  await w.closePanel();
  await w.tick(1000);

  expect(shown).toBe(CONSTRUCTS);
  expect(w.disk.get("t1")).toBe(CONSTRUCTS);
  expect(w.called("scratchpad_write_tab")).toBe(0);
});

it("Ctrl+click opens a wikilink", async () => {
  const shell = vi.fn(async (_target: string) => {});
  vi.doMock("@tauri-apps/plugin-shell", () => ({ open: shell }));
  const w = await openNotes({ t1: "[[Note|Alias]] [site](https://x.example)\nend" });
  const obsidian: unknown[] = [];
  fake.handlers.set("obsidian_open_uri", (args) => void obsidian.push(args.uri));
  const { obsidianConfigAtom, obsidianDefaultConfig } = await import("@/stores/obsidian");
  await w.run(() => w.appStore.set(obsidianConfigAtom, { ...obsidianDefaultConfig, vault_root: "/vaults/V" }));

  const clickBoth = async () => {
    for (const needle of ["Alias", "site"]) {
      await w.run(() => clickAt(w.view(), w.text().indexOf(needle) + 1, { ctrlKey: true }));
    }
    return { obsidian: obsidian.splice(0), shell: shell.mock.calls.splice(0).map(([target]) => target) };
  };
  const opened = { obsidian: ["obsidian://open?vault=V&file=Note"], shell: ["https://x.example"] };

  expect(line(w, 1).textContent).toBe("Alias site");
  expect(await clickBoth()).toEqual(opened);
  await clickMode(w);
  await w.select(w.text().length);
  expect(line(w, 1).textContent).toBe("[[Note|Alias]] [site](https://x.example)");
  expect(await clickBoth()).toEqual(opened);
  vi.doUnmock("@tauri-apps/plugin-shell");
});

describe("Switch between live preview and source", () => {
  it("The key switches the scratchpad", async () => {
    const w = await openNotes({ t1: "## T\nend" });
    const keys = await withShortcuts(w, { fileTab: true });
    await w.run(() => w.view().focus());
    await w.select(w.text().length);

    expect(firstLine(w)).toEqual(LIVE);
    await keys.leaderShiftM();
    expect(firstLine(w)).toEqual(SOURCE);
    await keys.leaderShiftM();
    expect(firstLine(w)).toEqual(LIVE);
    expect(keys.filePressed("Source")).toBe("true");
  });

  it("The key outside the scratchpad", async () => {
    const w = await openNotes({ t1: "## T\nend" });
    const keys = await withShortcuts(w, { fileTab: true });
    await w.run(() => keys.fileEditor().focus());
    expect(document.activeElement).toBe(keys.fileEditor());

    await keys.leaderShiftM();

    expect(keys.filePressed("Preview")).toBe("true");
    expect(firstLine(w)).toEqual(LIVE);
  });

  it("An agent does not switch the scratchpad", async () => {
    const w = await openNotes({ t1: "## T\nend" });
    await withShortcuts(w);
    const { runUiAction } = await import("@/lib/ctl/uiAction");
    await w.run(() => w.view().focus());
    expect(firstLine(w)).toEqual(LIVE);

    let result: unknown;
    await act(async () => {
      result = runUiAction({ id: "toggle-markdown-preview" });
    });
    await w.tick(50);

    expect(firstLine(w)).toEqual(LIVE);
    expect(result).toMatchObject({ effect: false });
  });

  it("The button switches the mode", async () => {
    const w = await openNotes({ t1: "" });
    await w.type("one");
    await w.select(2);
    expect(pressed()).toBe("true");

    await clickMode(w);

    expect(pressed()).toBe("false");
    expect(w.editorFocused()).toBe(true);
    expect(w.cursor()).toBe(2);
    await w.undo();
    expect(w.text()).toBe("");
  });

  it("The mode survives a restart", async () => {
    const before = await openNotes({ t1: "## T\nend" });
    expect(pressed()).toBe("true");
    await clickMode(before);
    expect(pressed()).toBe("false");
    cleanup();
    vi.clearAllTimers();

    const after = await openNotes({ t1: "## T\nend" });

    expect(after.appStore).not.toBe(before.appStore);
    expect(pressed()).toBe("false");
    expect(firstLine(after)).toEqual(SOURCE);
  });
});
