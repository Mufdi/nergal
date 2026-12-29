// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { RightPanel } from "@/components/layout/RightPanel";
import { LinearTaskDetail } from "@/components/linear/LinearTaskDetail";
import { TranscriptViewer } from "@/components/session/TranscriptViewer";
import * as terminalService from "@/components/terminal/terminalService";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { installMarkdownLinkKeys } from "@/lib/markdownLinkKeys";
import { annotationModeAtom } from "@/stores/annotations";
import { appStore } from "@/stores/jotaiStore";
import { linearDetailIssueIdAtom, linearIssuesAtom, type IssueView } from "@/stores/linear";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { planDocumentsAtom, planReviewStatusMapAtom, planStateMapAtom, defaultPlanState } from "@/stores/plan";
import { openTabAction, tabStateMapAtom, type TabType } from "@/stores/rightPanel";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

const REPO = "/work/proj";
const IMAGE = "![logo](https://e.example/a.png)";
const PLACEHOLDER = "[image: logo — click to load]";

let counter = 0;
let sessionId = "";
let uninstall = () => {};
let toTerminal: ReturnType<typeof vi.spyOn>[] = [];
const dispatch = Document.prototype.dispatchEvent;

const tick = async (ms = 100) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

const run = async (effect: () => void) => {
  await act(async () => effect());
  await tick();
};

function Keys({ children }: { children: ReactNode }) {
  useKeyboardShortcuts();
  return (
    <TooltipProvider delay={0}>
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      {children}
    </TooltipProvider>
  );
}

const mount = async (children: ReactNode) => {
  const view = render(
    <Provider store={appStore}>
      <Keys>{children}</Keys>
    </Provider>,
  );
  await tick();
  return view;
};

beforeEach(() => {
  vi.useFakeTimers();
  // happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters CodeMirror.
  document.dispatchEvent = (event: Event) =>
    event.type === "selectionchange" ? true : dispatch.call(document, event);
  fake.reset();
  resetFakeToast();
  counter += 1;
  sessionId = `links-s${counter}`;
  appStore.set(tabStateMapAtom, {});
  appStore.set(focusZoneAtom, "panel");
  appStore.set(annotationModeAtom, false);
  appStore.set(linearIssuesAtom, []);
  appStore.set(linearDetailIssueIdAtom, null);
  appStore.set(obsidianConfigAtom, { vault_root: "/work/V", vault_name: "V", render_wikilinks: true } as never);
  appStore.set(workspacesAtom, [
    {
      id: "w1",
      name: "proj",
      repo_path: REPO,
      sessions: [
        {
          id: sessionId,
          name: sessionId,
          workspace_id: "w1",
          worktree_path: null,
          worktree_branch: null,
          merge_target: null,
          status: "idle",
          created_at: 0,
          updated_at: 0,
        },
      ],
      created_at: 0,
      is_git: true,
    },
  ]);
  appStore.set(activeSessionIdAtom, sessionId);
  for (const cmd of ["get_annotations", "get_spec_annotations"]) fake.handlers.set(cmd, () => []);
  fake.handlers.set("browser_validate_url", (args) => args.url);
  toTerminal = [
    vi.spyOn(terminalService, "writeToSession"),
    vi.spyOn(terminalService, "sendSpecialKeyToActive"),
  ];
  uninstall = installMarkdownLinkKeys();
});

afterEach(() => {
  cleanup();
  uninstall();
  document.dispatchEvent = dispatch;
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const focused = () => document.activeElement as HTMLElement;
const panel = () => document.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
const link = (name: string) => screen.getByText(name, { selector: "a" });
const focus = (element: HTMLElement) => run(() => element.focus());

/// False when the app cancelled the key, which also keeps the webview from acting on it.
async function press(code: string, init: KeyboardEventInit = {}): Promise<boolean> {
  const key = code.startsWith("Key") ? code.slice(3).toLowerCase() : code === "NumpadEnter" ? "Enter" : code;
  let proceeded = true;
  await run(() => {
    proceeded = fireEvent.keyDown(focused(), { code, key, ...init });
  });
  return proceeded;
}

const release = (code: string) => run(() => void fireEvent.keyUp(focused(), { code, key: code }));

const tab = () => press("Tab");
const shiftTab = () => press("Tab", { shiftKey: true });

async function openPanelTab(type: TabType, id: string, data: Record<string, unknown>) {
  await mount(<RightPanel collapsed={false} />);
  await run(() => appStore.set(openTabAction, { tab: { id, type, label: id, data } }));
}

async function showPlan(content: string, { review = false } = {}) {
  const path = `${REPO}/plan-${sessionId}.md`;
  const plan = {
    ...defaultPlanState,
    content,
    original: content,
    path,
    claudeSessionId: review ? `claude-${sessionId}` : "",
    decisionPath: review ? `/work/decision-${sessionId}` : "",
  };
  appStore.set(planDocumentsAtom, { [path]: plan });
  appStore.set(planStateMapAtom, { [sessionId]: plan });
  appStore.set(planReviewStatusMapAtom, { [sessionId]: review ? "pending_review" : "idle" });
  await openPanelTab("plan", `plan:${sessionId}`, { path });
}

async function showFilePreview(content: string) {
  const path = `${REPO}/doc-${sessionId}.md`;
  fake.disk.set(fake.key(sessionId, path), content);
  await openPanelTab("file", `file:${path}`, { path, sessionId });
  await run(() => screen.getByRole("button", { name: "Preview" }).click());
}

const preview = () => panel().querySelector<HTMLElement>("[data-scrollable]")!;

function fakeLinear(description: string, comments: string[] = []): IssueView {
  const issue: IssueView = {
    id: `issue-${sessionId}`,
    identifier: "FRI-1",
    teamId: "team",
    title: "Issue",
    description,
    priority: 0,
    stateId: "todo",
    stateName: "Todo",
    stateType: "unstarted",
    url: "https://linear.example/FRI-1",
    stale: false,
    labels: [],
  };
  appStore.set(linearIssuesAtom, [issue]);
  fake.handlers.set("linear_read_issues", () => [issue]);
  fake.handlers.set("linear_issue_detail", () => ({
    comments: comments.map((body, i) => ({ id: `c${i}`, body, authorName: "A", createdAt: 0 })),
    attachments: [],
    relations: [],
    activity: [],
  }));
  fake.handlers.set("linear_read_team_states", () => [
    { id: "todo", name: "Todo", type: "unstarted" },
    { id: "progress", name: "In Progress", type: "started" },
  ]);
  fake.handlers.set("linear_read_team_cycles", () => []);
  return issue;
}

async function showLinearTab(description: string, comments: string[] = []) {
  const issue = fakeLinear(description, comments);
  await openPanelTab("linear-issue", `linear-issue:${issue.id}`, { issueId: issue.id });
  return issue;
}

const issueBody = () => document.querySelector<HTMLElement>("[data-linear-nav-root]")!;
const navCursor = () => document.querySelector<HTMLElement>("[data-nav-selected][data-nav-key]")?.dataset.navKey;

async function moveCursorTo(navKey: string) {
  for (let step = 0; step < 10 && navCursor() !== navKey; step += 1) await press("ArrowDown");
  expect(navCursor()).toBe(navKey);
}

const NOTE_PATH = "Notes/First.md";

async function showNote(bodies: Record<string, string>) {
  fake.handlers.set("read_vault_note", (args) => bodies[args.path as string]);
  fake.handlers.set("resolve_vault_note", (args) => `Notes/${args.name as string}.md`);
  await openPanelTab("obsidiannote", `note:${sessionId}`, { path: NOTE_PATH });
}

async function showVaultIssue(body: string) {
  const target = { workspaceId: "w1", projectDir: "Projects/p", id: "FRI-2" };
  fake.handlers.set("linear_vault_read_note", () => ({
    ...target,
    title: "Vault issue",
    linearStatus: "Backlog",
    linearStatusType: "backlog",
    labels: [],
    body,
    hash: "h",
    editable: true,
  }));
  await openPanelTab("linear-vault-issue", `vault:${sessionId}`, target);
}

async function holdEnter() {
  return [await press("Enter"), await press("Enter", { repeat: true }), await press("Enter", { repeat: true })];
}

/// The focused element is the image itself or a wrapper that holds nothing else.
const imageHasFocus = (name: string) => {
  const image = screen.getByRole("img", { name });
  const active = focused();
  return active === image || (active.childElementCount === 1 && active.firstElementChild === image);
};

describe("Tab moves between the links of a view", () => {
  it("Tab enters the links from the view", async () => {
    await showPlan("[a](https://a.example) and [b](https://b.example)");
    await focus(panel());

    await tab();
    expect(focused()).toBe(link("a"));
    await tab();
    expect(focused()).toBe(link("b"));
    await shiftTab();
    expect(focused()).toBe(link("a"));
  });

  it("Tab at either end does what the panel did before", async () => {
    await showPlan("[a](https://a.example) and [b](https://b.example)");

    await focus(link("b"));
    expect(await tab()).toBe(false);
    expect(focused()).toBe(link("b"));

    await focus(link("a"));
    expect(await shiftTab()).toBe(false);
    expect(focused()).toBe(link("a"));

    await focus(panel());
    await shiftTab();
    expect(focused()).toBe(panel());
    for (const spy of toTerminal) expect(spy).not.toHaveBeenCalled();
  });

  it("All blocks of one view form one sequence", async () => {
    await showLinearTab("[d](https://d.example)", ["[c](https://c.example)"]);
    await focus(link("d"));

    await tab();
    expect(focused()).toBe(link("c"));

    cleanup();
    appStore.set(tabStateMapAtom, {});
    fake.handlers.set("get_transcript", () => [
      { role: "assistant", content: "[t](https://t.example)" },
      { role: "assistant", content: "[u](https://u.example)" },
    ]);
    await openPanelTab("transcript", `transcript:${sessionId}`, { sessionId });
    await focus(panel());

    await tab();
    expect(focused()).toBe(link("t"));
    await tab();
    expect(focused()).toBe(link("u"));
  });

  it("Placeholders and note links are stops", async () => {
    await showFilePreview(`${IMAGE} [[Note]]`);
    await focus(preview());

    await tab();
    expect(focused()).toBe(screen.getByRole("button", { name: PLACEHOLDER }));
    await tab();
    expect(focused()).toBe(link("Note"));
  });

  it("A view with no links behaves as before", async () => {
    await showPlan("# Title");
    await focus(panel());

    expect(await tab()).toBe(false);
    expect(focused()).toBe(panel());
  });

  it("A text field keeps its Tab", async () => {
    await showLinearTab("[d](https://d.example)");
    const field = panel().querySelector("textarea")!;
    await focus(field);

    expect(await tab()).toBe(true);
    expect(focused()).toBe(field);
  });
});

describe("Enter activates the focused link or placeholder", () => {
  it.each(["Enter", "NumpadEnter"])("Enter opens the focused link once", async (code) => {
    await showPlan("[a](https://a.example)");
    await focus(link("a"));

    const proceeded = [
      await press(code),
      await press(code, { repeat: true }),
      await press(code, { repeat: true }),
    ];

    expect(fake.opened).toEqual(["https://a.example"]);
    expect(proceeded).toEqual([false, false, false]);
    expect(focused()).toBe(link("a"));
  });

  it("Enter on a refused link behaves as a click", async () => {
    await showPlan("[x](irc://example.com/a)");
    await focus(link("x"));

    await press("Enter");

    expect(fakeToast.raised.map(({ type, message }) => ({ type, message }))).toEqual([
      { type: "error", message: "Link not opened" },
    ]);
    expect(fake.opened).toEqual([]);
    expect(fake.called("obsidian_open_uri")).toEqual([]);
  });

  it("Enter loads an image and the next Tab goes on", async () => {
    await showFilePreview(`${IMAGE} [b](https://b.example)`);
    await focus(screen.getByRole("button", { name: PLACEHOLDER }));

    await press("Enter");

    expect(screen.queryByRole("img", { name: "logo" })).not.toBeNull();
    expect(fake.opened).toEqual([]);
    expect(imageHasFocus("logo")).toBe(true);
    await tab();
    expect(focused()).toBe(link("b"));
  });

  it("Enter keeps the link focused in a Linear issue", async () => {
    await showLinearTab("[d](https://d.example)");
    await focus(issueBody());
    await moveCursorTo("open");
    await focus(link("d"));

    await press("Enter");

    expect(fake.opened).toEqual(["https://d.example"]);
    expect(focused()).toBe(link("d"));
  });

  it("Enter on a link in annotation mode only follows the link", async () => {
    await showPlan("[a](https://a.example)", { review: true });
    await run(() => appStore.set(annotationModeAtom, true));
    await focus(link("a"));
    const toolbar = () => document.querySelector("[data-annotation-toolbar]");

    await press("Enter");
    expect(fake.opened).toEqual(["https://a.example"]);
    expect(toolbar()).toBeNull();

    const repeats = [await press("Enter", { repeat: true }), await press("Enter", { repeat: true })];
    expect(repeats).toEqual([false, false]);
    expect(fake.opened).toEqual(["https://a.example"]);
    expect(toolbar()).toBeNull();
  });

  it("A held Enter on a placeholder does nothing more in a vault issue", async () => {
    await showVaultIssue(`${IMAGE} [b](https://b.example)`);
    await focus(panel().querySelector<HTMLElement>("[data-scrollable]")!.closest<HTMLElement>("[tabindex='0']")!);
    await moveCursorTo("edit");
    await focus(screen.getByRole("button", { name: PLACEHOLDER }));

    const proceeded = await holdEnter();

    expect(screen.queryByRole("img", { name: "logo" })).not.toBeNull();
    expect(imageHasFocus("logo")).toBe(true);
    expect(panel().querySelector(".cm-editor")).toBeNull();
    expect(fake.opened).toEqual([]);
    expect(proceeded.slice(1)).toEqual([false, false]);
    await release("Enter");
    await tab();
    expect(focused()).toBe(link("b"));
  });
});

describe("A popup of the view owns its keys", () => {
  it("A popup of the view takes Enter and Escape", async () => {
    await showLinearTab("[d](https://d.example)");
    const openPicker = () => run(() => document.querySelector<HTMLElement>("[data-nav-key='status']")!.click());
    const picker = () => document.querySelector("[data-floating-popup]");

    await openPicker();
    await press("ArrowDown");
    await focus(link("d"));
    await press("Enter");

    expect(fake.called("linear_set_issue_state").map((call) => call.args.stateId)).toEqual(["progress"]);
    expect(fake.opened).toEqual([]);
    expect(focused()).toBe(issueBody());

    await focus(link("d"));
    await openPicker();
    await focus(link("d"));
    expect(picker()).not.toBeNull();
    await press("Escape");

    expect(picker()).toBeNull();
    expect(fake.opened).toEqual([]);
    expect(focused()).toBe(issueBody());
  });
});

describe("Escape gives the focus back to the view", () => {
  it("Escape returns to the view", async () => {
    await showPlan("[a](https://a.example) [b](https://b.example)");
    await focus(link("b"));

    await press("Escape");
    expect(focused()).toBe(panel());
    await tab();
    expect(focused()).toBe(link("a"));
  });

  it("Escape in a floating detail closes it on the second press", async () => {
    const issue = fakeLinear("[d](https://d.example)");
    await mount(<LinearTaskDetail />);
    await run(() => appStore.set(linearDetailIssueIdAtom, issue.id));
    const body = link("d").closest<HTMLElement>("[tabindex='0']")!;
    await focus(link("d"));

    await press("Escape");
    expect(appStore.get(linearDetailIssueIdAtom)).toBe(issue.id);
    expect(focused()).toBe(body);

    await press("Escape");
    expect(appStore.get(linearDetailIssueIdAtom)).toBeNull();
  });
});

describe("The keys of the view keep working", () => {
  it("A review letter works from a link", async () => {
    await showPlan("[a](https://a.example)", { review: true });
    await focus(link("a"));

    await press("KeyA");

    expect(fake.called("submit_plan_decision").map((call) => call.args.approved)).toEqual([true]);
  });

  it("Arrows move the issue cursor and the link keeps the focus", async () => {
    await showLinearTab("[d](https://d.example)");
    await focus(link("d"));
    const d = link("d");

    await press("ArrowDown");
    const first = navCursor();
    expect(first).toBeDefined();
    expect(focused()).toBe(d);
    await press("ArrowDown");

    expect(navCursor()).not.toBe(first);
    expect(focused()).toBe(d);
  });

  it("Arrows leave an empty comment field and stay in one with text", async () => {
    await showLinearTab("[d](https://d.example)");
    const field = panel().querySelector("textarea")!;
    await focus(field);

    await press("ArrowUp");
    expect(focused()).toBe(issueBody());
    expect(navCursor()).toBe("open");

    await run(() => void fireEvent.change(field, { target: { value: "draft" } }));
    await focus(field);
    expect(await press("ArrowUp")).toBe(true);
    expect(focused()).toBe(field);
  });

  function overflowing(scroller: HTMLElement) {
    Object.defineProperties(scroller, {
      clientHeight: { configurable: true, value: 100 },
      scrollHeight: { configurable: true, value: 1100 },
    });
    scroller.scrollBy = ((_x: number, y: number) => void (scroller.scrollTop += y)) as typeof scroller.scrollBy;
    return scroller;
  }

  it("Down scrolls the text before the comment field", async () => {
    await showLinearTab("[d](https://d.example)");
    await focus(issueBody());
    for (let i = 0; i < 10 && navCursor() !== "open"; i += 1) await press("ArrowDown");
    const scroller = overflowing(issueBody());
    panel().querySelector("textarea")!.getBoundingClientRect = () => ({ top: 1000, bottom: 1040 }) as DOMRect;

    await press("ArrowDown");

    expect(scroller.scrollTop).toBe(48);
    expect(navCursor()).toBe("open");
  });

  it("Down scrolls a vault note after its last action", async () => {
    await showVaultIssue("long text");
    const scroller = overflowing(panel().querySelector<HTMLElement>("[data-scrollable]")!);
    const last = Array.from(panel().querySelectorAll<HTMLElement>("[data-nav-key]")).pop()!;
    await run(() => void fireEvent.click(last.closest("[data-nav-key]")!.parentElement!));
    for (let i = 0; i < 3; i += 1) await press("ArrowDown");
    const cursor = navCursor();
    const before = scroller.scrollTop;

    await press("ArrowDown");
    expect(scroller.scrollTop).toBe(before + 48);
    await press("ArrowUp");

    expect(scroller.scrollTop).toBe(before);
    expect(navCursor()).toBe(cursor);
  });

  it("A panel refresh keeps the transcript link focused", async () => {
    fake.handlers.set("get_transcript", () => [{ role: "assistant", content: "[t](https://t.example)" }]);
    const host = () => (
      <Provider store={appStore}>
        <div data-focus-zone="panel" tabIndex={-1}>
          <TranscriptViewer sessionId={sessionId} />
        </div>
      </Provider>
    );
    const view = render(host());
    await tick();
    const t = link("t");
    await focus(t);

    await run(() => view.rerender(host()));

    expect(link("t")).toBe(t);
    expect(focused()).toBe(t);
  });
});

describe("A note link that opens another note keeps the focus in the panel", () => {
  it("A note link that opens another note", async () => {
    await showNote({ [NOTE_PATH]: "[[Other]]", "Notes/Other.md": "Second body" });
    await focus(link("Other"));

    await press("Enter");

    expect(screen.queryByText("Second body")).not.toBeNull();
    expect(focused()).toBe(panel());
  });
});
