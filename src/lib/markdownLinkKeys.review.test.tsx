// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CommandPalette } from "@/components/command/CommandPalette";
import { RightPanel } from "@/components/layout/RightPanel";
import { StatusBar } from "@/components/layout/StatusBar";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { confirm } from "@/lib/confirm";
import { installMarkdownLinkKeys } from "@/lib/markdownLinkKeys";
import { localhostPortsAtom, portsPopoverOpenAtom } from "@/stores/browser";
import { appStore } from "@/stores/jotaiStore";
import { clearNotificationsAtom, notificationHistoryOpenAtom } from "@/stores/notifications";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { defaultPlanState, planDocumentsAtom, planStateMapAtom } from "@/stores/plan";
import { openTabAction, tabStateMapAtom, type TabType } from "@/stores/rightPanel";
import { commandPaletteOpenAtom, focusZoneAtom, paletteArmedAtom } from "@/stores/shortcuts";
import { toastsAtom } from "@/stores/toast";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { fake } from "@/test/fakeFileBackend";
import { resetFakeToast } from "@/test/fakeToast";

vi.mock("@/lib/confirm", () => ({ confirm: vi.fn(async () => false) }));

const REPO = "/work/proj";

let counter = 0;
let sessionId = "";
let uninstall = () => {};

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
  return <TooltipProvider delay={0}>{children}</TooltipProvider>;
}

const mount = async (children: ReactNode) => {
  render(
    <Provider store={appStore}>
      <Keys>{children}</Keys>
    </Provider>,
  );
  await tick();
};

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  resetFakeToast();
  vi.mocked(confirm).mockClear();
  counter += 1;
  sessionId = `links-review-s${counter}`;
  appStore.set(tabStateMapAtom, {});
  appStore.set(focusZoneAtom, "panel");
  appStore.set(notificationHistoryOpenAtom, false);
  appStore.set(portsPopoverOpenAtom, false);
  appStore.set(commandPaletteOpenAtom, false);
  appStore.set(paletteArmedAtom, true);
  appStore.set(localhostPortsAtom, []);
  appStore.set(clearNotificationsAtom);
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
  fake.handlers.set("get_annotations", () => []);
  uninstall = installMarkdownLinkKeys();
});

afterEach(() => {
  cleanup();
  uninstall();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const focused = () => document.activeElement as HTMLElement;
const panel = () => document.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
const link = (name: string) => screen.getByText(name, { selector: "a" });
const focus = (element: HTMLElement) => run(() => element.focus());
const press = (key: string) => run(() => void fireEvent.keyDown(focused(), { key, code: key }));

async function openPanelTab(type: TabType, id: string, data: Record<string, unknown>) {
  await run(() => appStore.set(openTabAction, { tab: { id, type, label: id, data } }));
}

async function showPlan(content: string, surfaces: ReactNode = null) {
  const path = `${REPO}/plan-${sessionId}.md`;
  const plan = { ...defaultPlanState, content, original: content, path };
  appStore.set(planDocumentsAtom, { [path]: plan });
  appStore.set(planStateMapAtom, { [sessionId]: plan });
  await mount(
    <>
      <RightPanel collapsed={false} />
      {surfaces}
    </>,
  );
  await openPanelTab("plan", `plan:${sessionId}`, { path });
}

describe("An open popup outside the view owns its keys", () => {
  it("The notification history takes Enter and Escape", async () => {
    await showPlan("[a](https://a.example)", <StatusBar />);
    await run(() => void appStore.set(toastsAtom, { message: "Build finished", type: "info" }));
    await focus(link("a"));
    await run(() => appStore.set(notificationHistoryOpenAtom, true));
    expect(focused()).toBe(link("a"));

    await press("Enter");
    expect.soft(fake.clipboard).toEqual(["Build finished"]);
    expect.soft(fake.opened).toEqual([]);

    await press("Escape");
    expect(appStore.get(notificationHistoryOpenAtom)).toBe(false);
  });

  it("The ports list takes Enter", async () => {
    fake.handlers.set("port_process_info", () => ({ label: "vite", project: null, kind: "process", pid: 1 }));
    appStore.set(localhostPortsAtom, [3000]);
    await showPlan("[a](https://a.example)", <StatusBar />);
    await focus(link("a"));
    await run(() => appStore.set(portsPopoverOpenAtom, true));
    expect(focused()).toBe(link("a"));

    await press("Enter");

    expect.soft(vi.mocked(confirm).mock.calls.map(([options]) => options.title)).toEqual(["Free port :3000?"]);
    expect(fake.opened).toEqual([]);
  });

  it("A palette opened by an agent closes with one Escape", async () => {
    await showPlan("[a](https://a.example)", <CommandPalette />);
    await focus(link("a"));
    await run(() => {
      appStore.set(paletteArmedAtom, false);
      appStore.set(commandPaletteOpenAtom, true);
    });
    expect(focused()).toBe(link("a"));

    await press("Escape");

    expect(appStore.get(commandPaletteOpenAtom)).toBe(false);
    expect(fake.opened).toEqual([]);
  });
});

const FOOTNOTE = "text[^1] [b](https://b.example)\n\n[^1]: note";

/// Records what the webview would still navigate to, and which elements were scrolled into view.
function watchFragmentLinks() {
  const navigated: string[] = [];
  const scrolled: Element[] = [];
  const onClick = (event: MouseEvent) => {
    const anchor = (event.target as Element).closest("a[href^='#']");
    if (anchor && !event.defaultPrevented) navigated.push(anchor.getAttribute("href")!);
  };
  // On `window`, so it runs after React's handlers had the chance to cancel the click.
  window.addEventListener("click", onClick);
  vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(function (this: Element) {
    scrolled.push(this);
  });
  return { navigated, scrolled, stop: () => window.removeEventListener("click", onClick) };
}

const footnoteLinkIn = (root: ParentNode) => root.querySelector<HTMLElement>("a[data-footnote-ref]")!;
const footnoteIn = (root: ParentNode) => root.querySelector<HTMLElement>("li[id$='fn-1']")!;

describe("Enter activates the focused link or placeholder", () => {
  it("Enter on a footnote link keeps the focus on the link", async () => {
    await showPlan(FOOTNOTE);
    const reference = footnoteLinkIn(panel());
    await focus(reference);
    const watch = watchFragmentLinks();

    await press("Enter");
    watch.stop();

    expect.soft(watch.navigated).toEqual([]);
    expect.soft(watch.scrolled).toContain(footnoteIn(panel()));
    expect.soft(fake.opened).toEqual([]);
    expect.soft(focused()).toBe(reference);
    await press("Tab");
    expect(focused()).toBe(link("b"));
  });

  it("Enter on a footnote link keeps the focus on the link: the footnote of its own view scrolls", async () => {
    await mount(
      <div data-focus-zone="panel" tabIndex={-1}>
        <MarkdownView content={FOOTNOTE} />
        <MarkdownView content={FOOTNOTE} />
      </div>,
    );
    const [first, second] = Array.from(panel().querySelectorAll<HTMLElement>("[data-markdown-view]"));
    expect(footnoteIn(second).id).toBe(footnoteIn(first).id);
    await focus(footnoteLinkIn(second));
    const watch = watchFragmentLinks();

    await press("Enter");
    watch.stop();

    expect.soft(watch.scrolled).toContain(footnoteIn(second));
    expect(watch.scrolled).not.toContain(footnoteIn(first));
  });
});

describe("A note link that opens another note keeps the focus in the panel", () => {
  it("A note link to the note already open keeps its focus", async () => {
    const path = "Notes/This.md";
    fake.handlers.set("read_vault_note", () => "[[This#Heading]]");
    fake.handlers.set("resolve_vault_note", () => path);
    await mount(<RightPanel collapsed={false} />);
    await openPanelTab("obsidiannote", `note:${sessionId}`, { path });
    const noteLink = panel().querySelector<HTMLElement>("[data-markdown-view] a")!;
    await focus(noteLink);

    await press("Enter");

    expect(fake.called("resolve_vault_note")).toHaveLength(1);
    expect(fake.called("read_vault_note").map((call) => call.args.path)).toEqual([path]);
    expect(focused()).toBe(noteLink);
  });
});
