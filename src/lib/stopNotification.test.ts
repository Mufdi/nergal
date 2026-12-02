import { describe, it, expect } from "vitest";
import { stopNotificationTitle } from "@/lib/stopNotification";

describe("stopNotificationTitle", () => {
  it.each([
    ["codex", "Codex stopped"],
    ["claude-code", "Claude stopped"],
    [undefined, "Claude stopped"],
  ])("names the agent for %s", (agentId, title) => {
    expect(stopNotificationTitle(agentId)).toBe(title);
  });
});
