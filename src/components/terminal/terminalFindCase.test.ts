import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchResult } from "@/lib/types";
import { FindController } from "./terminalFind";

const RESULT: SearchResult = { matches: [], truncated: false, altScreen: false, epoch: 0 };

function setup() {
  const invoke = vi.fn(() => Promise.resolve(RESULT));
  const controller = new FindController({
    sessionId: "s1",
    invoke,
    isBarFocused: () => false,
    isRegistered: () => true,
    onChange: vi.fn(),
    focusInputElement: vi.fn(),
  });
  controller.setView({ viewportTop: 0, rows: 5, reflowEpoch: 0, isAltScreen: false });
  controller.open();
  return { controller, invoke };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("case toggle across close and reopen", () => {
  it("reports the toggle the search will use", () => {
    const { controller } = setup();
    expect(controller.isCaseSensitive()).toBe(false);
    controller.setCaseSensitive(true);
    expect(controller.isCaseSensitive()).toBe(true);
  });

  it("resets with the query on close so the remounted bar and the search agree", async () => {
    const { controller, invoke } = setup();
    controller.setCaseSensitive(true);
    controller.close();
    controller.open();

    expect(controller.isCaseSensitive()).toBe(false);
    controller.setQuery("error");
    await vi.advanceTimersByTimeAsync(150);
    expect(invoke).toHaveBeenCalledWith("terminal_search", expect.objectContaining({ caseSensitive: false }));
  });
});
