// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LinearPanel } from "@/components/linear/LinearPanel";
import { TooltipProvider } from "@/components/ui/tooltip";
import { appStore } from "@/stores/jotaiStore";
import {
  linearAssignedToMeAtom,
  linearGroupByAtom,
  linearIssuesAtom,
  type IssueView,
} from "@/stores/linear";

function issue(n: number): IssueView {
  return {
    id: `id-${n}`,
    identifier: `FRI-${n}`,
    teamId: "team",
    title: `Title ${n}`,
    priority: 0,
    stateId: "todo",
    stateName: "Todo",
    stateType: "unstarted",
    assigneeName: "Ana",
    url: `https://linear.example/${n}`,
    stale: false,
    labels: [],
  };
}

const tick = () => act(async () => void (await vi.advanceTimersByTimeAsync(300)));

async function open(count: number) {
  appStore.set(linearIssuesAtom, Array.from({ length: count }, (_, i) => issue(i + 1)));
  render(
    <Provider store={appStore}>
      <TooltipProvider delay={0}>
        <LinearPanel />
      </TooltipProvider>
    </Provider>,
  );
  await tick();
}

const row = (n: number) => document.querySelector<HTMLElement>(`[data-issue-id='id-${n}']`)!;
const tip = () =>
  document.querySelector<HTMLElement>("[data-slot='tooltip-content'][data-open]")?.textContent ?? null;

async function over(el: Element, pointerType = "mouse") {
  await act(async () => void fireEvent.pointerOver(el, { pointerType }));
  await tick();
}

describe("tooltips of the Linear rows", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    appStore.set(linearGroupByAtom, "state");
    appStore.set(linearAssignedToMeAtom, false);
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it("mounts no tooltip trigger per row", async () => {
    await open(1);
    const one = document.querySelectorAll("[data-slot='tooltip-trigger']").length;
    cleanup();
    await open(30);
    expect(document.querySelectorAll("[data-issue-id]")).toHaveLength(30);
    expect(document.querySelectorAll("[data-slot='tooltip-trigger']")).toHaveLength(one);
  });

  it("names the title, the state, the assignee and the action under the pointer", async () => {
    await open(2);
    await over(screen.getByText("Title 1"));
    expect(tip()).toBe("Title 1");
    await over(row(2).querySelector("[data-tip='Todo']")!);
    expect(tip()).toBe("Todo");
    await over(screen.getAllByText("AN")[1]);
    expect(tip()).toBe("Ana");
    await over(row(2).querySelector("[aria-label^='Send'] svg")!);
    expect(tip()).toMatch(/^Send/);
  });

  it("closes on a press, off a labelled element and out of the panel", async () => {
    await open(1);
    const title = screen.getByText("Title 1");
    await over(title);
    expect(tip()).toBe("Title 1");
    await act(async () => void fireEvent.pointerDown(title));
    await tick();
    expect(tip()).toBeNull();
    await over(title);
    await over(row(1));
    expect(tip()).toBeNull();
    await over(title);
    await act(async () => void fireEvent.pointerLeave(document.querySelector("[data-focus-zone='linear']")!));
    await tick();
    expect(tip()).toBeNull();
  });

  it("ignores touch", async () => {
    await open(1);
    await over(screen.getByText("Title 1"), "touch");
    expect(tip()).toBeNull();
  });
});
