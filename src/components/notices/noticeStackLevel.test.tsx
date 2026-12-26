// @vitest-environment happy-dom
import { act, cleanup, render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { WhichKeyPopover } from "@/components/command/WhichKeyPopover";
import { NoticeStack } from "@/components/notices/NoticeStack";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { leaderPendingAtom } from "@/stores/leader";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => []),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ focusActive: () => {} }));

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function level(element: Element | null): number {
  let highest = 0;
  for (let el = element; el && el !== document.body; el = el.parentElement) {
    for (const name of el.classList) highest = Math.max(highest, Number(/^z-\[?(\d+)\]?$/.exec(name)?.[1] ?? 0));
  }
  return highest;
}

describe("what a toast never hides", () => {
  it("keeps the which-key hint and tooltips above the stack", async () => {
    const store = createStore();
    render(
      <Provider store={store}>
        <NoticeStack />
        <WhichKeyPopover />
        <TooltipProvider>
          <Tooltip open>
            <TooltipTrigger>anchor</TooltipTrigger>
            <TooltipContent>name</TooltipContent>
          </Tooltip>
        </TooltipProvider>
      </Provider>,
    );
    const stack = level(document.querySelector("[data-toast-region]"));
    expect(stack).toBeGreaterThan(50);
    expect(level(document.querySelector('[data-slot="tooltip-content"]'))).toBeGreaterThan(stack);

    for (const mode of ["chord", "raw"]) {
      await act(async () => {
        store.set(leaderPendingAtom, { mode } as never);
        await vi.advanceTimersByTimeAsync(5000);
      });
      expect(level(document.querySelector("[data-nergal-overlay]")), mode).toBeGreaterThan(stack);
    }
  });
});
