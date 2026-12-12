import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchResult } from "@/lib/types";
import { FindController } from "./terminalFind";

const RESULT: SearchResult = {
  matches: [{ segments: [{ stableRow: 7, startCol: 0, endCol: 1 }] }],
  truncated: false,
  altScreen: false,
  epoch: 3,
};

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("find in an aux shell", () => {
  it("searches and scrolls the session id of the shell it was created for", async () => {
    const invoke = vi.fn((command: string) => Promise.resolve(command === "terminal_search" ? RESULT : "scrolled"));
    const controller = new FindController({
      sessionId: "shell:abc",
      invoke,
      isBarFocused: () => false,
      isRegistered: () => true,
      onChange: vi.fn(),
      focusInputElement: vi.fn(),
    });
    controller.setView({ viewportTop: 0, rows: 5, reflowEpoch: 3, isAltScreen: false });
    controller.open();
    controller.setQuery("x");
    await vi.advanceTimersByTimeAsync(150);

    const calls = invoke.mock.calls as unknown as [string, Record<string, unknown>][];
    expect(calls.map(([command]) => command)).toEqual(["terminal_search", "terminal_scroll_to_row"]);
    for (const [, args] of calls) expect(args.sessionId).toBe("shell:abc");
  });
});
