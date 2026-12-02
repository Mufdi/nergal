import { beforeEach, describe, expect, it, vi } from "vitest";
import { settleOnAgentReady } from "./agentReady";
import { settleOnAgentStatus } from "./agentStatusReady";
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

describe("settleOnAgentStatus", () => {
  it("releases the in-flight id on the first status update of that session, without waiting for the timeout", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentStatus(queue, { session_id: "s1" });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1", "s2"]);
  });

  it("ignores a status update of another session", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentStatus(queue, { session_id: "s2" });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1"]);
  });

  it("ignores a status update without a session id", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentStatus(queue, {});
    settleOnAgentStatus(queue, { session_id: "" });
    settleOnAgentStatus(queue, { session_id: null });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1"]);
  });

  it("does not skip the timeout fallback when no update arrives", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    await vi.advanceTimersByTimeAsync(7999);
    expect(granted).toEqual(["s1"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(granted).toEqual(["s1", "s2"]);
  });

  it("keeps the session_start hook rule working alongside the status rule", async () => {
    const granted = inFlightWithNext();
    await vi.advanceTimersByTimeAsync(0);
    queue.started("s1");
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s1" });
    await vi.advanceTimersByTimeAsync(0);
    expect(granted).toEqual(["s1", "s2"]);
  });
});
