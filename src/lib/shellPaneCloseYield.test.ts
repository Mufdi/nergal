import { describe, expect, it } from "vitest";
import { shouldYieldToAgent } from "@/lib/agentYield";

describe("shouldYieldToAgent with a shell pane close", () => {
  it("does not yield an app-scope key in the terminal zone when it closes a shell pane under ownership agent", () => {
    expect(
      shouldYieldToAgent({ ownership: "agent", scope: "app", targetZone: "terminal", closesShellPane: true }),
    ).toBe(false);
  });

  it("still yields the same key when it does not close a shell pane", () => {
    expect(
      shouldYieldToAgent({ ownership: "agent", scope: "app", targetZone: "terminal", closesShellPane: false }),
    ).toBe(true);
  });
});
