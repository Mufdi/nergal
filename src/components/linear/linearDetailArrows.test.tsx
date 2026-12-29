// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LinearTaskDetail } from "@/components/linear/LinearTaskDetail";
import { TooltipProvider } from "@/components/ui/tooltip";
import { appStore } from "@/stores/jotaiStore";
import { linearDetailIssueIdAtom, linearIssuesAtom, type IssueView } from "@/stores/linear";
import { fake } from "@/test/fakeFileBackend";

const ISSUE: IssueView = {
  id: "issue-arrows",
  identifier: "FRI-1",
  teamId: "team",
  title: "Issue",
  description: "A long text",
  priority: 0,
  stateId: "todo",
  stateName: "Todo",
  stateType: "unstarted",
  url: "https://linear.example/FRI-1",
  stale: false,
  labels: [],
};

const tick = async (ms = 100) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

const cursor = () => document.querySelector<HTMLElement>("[data-nav-selected][data-nav-key]")?.dataset.navKey;

async function press(...codes: string[]) {
  for (const code of codes) {
    await act(async () => void fireEvent.keyDown(document.activeElement!, { code, key: code }));
    await tick();
  }
}

async function openLongIssue(): Promise<HTMLElement> {
  render(
    <Provider store={appStore}>
      <TooltipProvider delay={0}>
        <LinearTaskDetail />
      </TooltipProvider>
    </Provider>,
  );
  await act(async () => appStore.set(linearDetailIssueIdAtom, ISSUE.id));
  await tick();
  const text = document.querySelector<HTMLElement>("main")!;
  const box = (top: number, bottom: number) => ({ top, bottom }) as DOMRect;
  Object.defineProperties(text, {
    clientHeight: { configurable: true, value: 100 },
    scrollHeight: { configurable: true, value: 1100 },
  });
  text.scrollBy = ((_x: number, y: number) => {
    text.scrollTop = Math.min(1000, Math.max(0, text.scrollTop + y));
  }) as typeof text.scrollBy;
  text.getBoundingClientRect = () => box(0, 100);
  text.querySelector<HTMLElement>("[data-nav-key='comment']")!.getBoundingClientRect = () =>
    box(1050 - text.scrollTop, 1090 - text.scrollTop);
  return text;
}

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  appStore.set(linearIssuesAtom, [ISSUE]);
  appStore.set(linearDetailIssueIdAtom, null);
  fake.handlers.set("linear_read_issues", () => [ISSUE]);
  fake.handlers.set("linear_issue_detail", () => ({ comments: [], attachments: [], relations: [], activity: [] }));
  fake.handlers.set("linear_read_team_states", () => []);
  fake.handlers.set("linear_read_team_cycles", () => []);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("The arrows read the text of an issue", () => {
  it("The first Down reads the text of a floating issue", async () => {
    const text = await openLongIssue();

    await press("ArrowDown");
    expect(text.scrollTop).toBe(48);
    await press("ArrowDown");
    expect(text.scrollTop).toBe(96);
    expect(cursor()).toBeUndefined();

    await press("ArrowUp", "ArrowUp", "ArrowUp");
    expect(text.scrollTop).toBe(0);
    expect(cursor()).toBeUndefined();
  });

  it("Right and Left move between the text and the properties", async () => {
    const text = await openLongIssue();
    await press("ArrowDown");

    await press("ArrowRight");
    expect(cursor()).toBe("status");
    expect(text.scrollTop).toBe(48);

    await press("ArrowDown");
    expect(cursor()).toBe("cycle");
    expect(text.scrollTop).toBe(48);

    await press("ArrowLeft");
    expect(cursor()).toBeUndefined();
    await press("ArrowDown");
    expect(text.scrollTop).toBe(96);
  });

  it("The arrows work when a slow first frame leaves the focus on the window frame", async () => {
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => setTimeout(() => run(0), 90));
    vi.stubGlobal("cancelAnimationFrame", (id: ReturnType<typeof setTimeout>) => clearTimeout(id));
    const text = await openLongIssue();
    expect(text.contains(document.activeElement) || document.activeElement!.contains(text)).toBe(true);

    await press("ArrowDown");
    expect(text.scrollTop).toBe(48);
  });

  it("The arrows work from the frame of the window and from its header", async () => {
    const text = await openLongIssue();
    const card = document.querySelector<HTMLElement>("[data-floating-panel-id] > [tabindex='-1']")!;

    card.focus();
    await press("ArrowDown");
    expect(text.scrollTop).toBe(48);

    card.querySelector<HTMLElement>("button:not([data-nav-key])")!.focus();
    await press("ArrowDown");
    expect(text.scrollTop).toBe(96);
    expect(text.parentElement!.contains(document.activeElement)).toBe(true);
  });

  it("The arrows walk every action when the text fits in the window", async () => {
    const text = await openLongIssue();
    Object.defineProperty(text, "scrollHeight", { configurable: true, value: 100 });

    await press("ArrowDown");
    expect(cursor()).toBe("status");
    await press("ArrowDown");
    expect(cursor()).toBe("cycle");
    await press("ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown");
    await press("ArrowUp");
    expect(cursor()).toBe("open");
  });
});
