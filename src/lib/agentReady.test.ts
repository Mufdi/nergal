import { beforeEach, describe, expect, it, vi } from "vitest";
import { settleOnAgentReady } from "./agentReady";
import { createLaunchQueue, type LaunchQueue } from "./launchQueue";

let queue: LaunchQueue;

beforeEach(() => {
  vi.useFakeTimers();
  queue = createLaunchQueue({
    timeoutMs: 8000,
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
    onChange: () => {},
  });
});

function inFlightWithNext() {
  queue.enqueue(["s1", "s2"]);
  const granted: string[] = [];
  void queue.turn("s1").then(() => granted.push("s1"));
  void queue.turn("s2").then(() => granted.push("s2"));
  return granted;
}

describe("settleOnAgentReady", () => {
  it("releases the in-flight id on the session_start hook of that session", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s1" });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1", "s2"]);
  });

  it("ignores hook events of the same session that are not session_start", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentReady(queue, { event_type: "pre_tool_use", nergal_session_id: "s1" });
    settleOnAgentReady(queue, { event_type: "stop", nergal_session_id: "s1" });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1"]);
  });

  it("ignores a session_start of another session or without a Nergal session id", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s2" });
    settleOnAgentReady(queue, { event_type: "session_start" });
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: null });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1"]);
  });
});
