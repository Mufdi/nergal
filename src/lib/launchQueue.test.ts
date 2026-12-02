import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createLaunchQueue, type LaunchQueue } from "./launchQueue";

const TIMEOUT_MS = 8000;

let onChange: ReturnType<typeof vi.fn<(ids: string[]) => void>>;
let queue: LaunchQueue;

beforeEach(() => {
  vi.useFakeTimers();
  onChange = vi.fn<(ids: string[]) => void>();
  queue = createLaunchQueue({
    timeoutMs: TIMEOUT_MS,
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
    onChange,
  });
});

afterEach(() => {
  vi.useRealTimers();
});

type Probe = { result: "pending" | boolean };

function ask(id: string): Probe {
  const probe: Probe = { result: "pending" };
  void queue.turn(id).then((v) => {
    probe.result = v;
  });
  return probe;
}

const flush = () => vi.advanceTimersByTimeAsync(0);

describe("the launch queue", () => {
  it("grants turns in enqueue order", async () => {
    queue.enqueue(["s2", "s1", "s3"]);
    const order: string[] = [];
    for (const id of ["s1", "s3", "s2"]) void queue.turn(id).then(() => order.push(id));
    await flush();
    expect(order).toEqual(["s2"]);
    queue.settled("s2");
    await flush();
    queue.settled("s1");
    await flush();
    expect(order).toEqual(["s2", "s1", "s3"]);
  });

  it("holds the next start until the one in flight settles", async () => {
    queue.enqueue(["s2", "s1"]);
    const s2 = ask("s2");
    const s1 = ask("s1");
    await flush();
    expect(s2.result).toBe(true);
    queue.started("s2");
    await vi.advanceTimersByTimeAsync(3000);
    expect(s1.result).toBe("pending");
    queue.settled("s2");
    await flush();
    expect(s1.result).toBe(true);
  });

  it("releases a silent session after the timeout from started", async () => {
    queue.enqueue(["s2", "s1"]);
    ask("s2");
    const s1 = ask("s1");
    await flush();
    queue.started("s2");
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    expect(s1.result).toBe("pending");
    await vi.advanceTimersByTimeAsync(1);
    expect(s1.result).toBe(true);
  });

  it("does not block on a failed start", async () => {
    queue.enqueue(["s2", "s1"]);
    ask("s2");
    const s1 = ask("s1");
    await flush();
    queue.drop("s2");
    await flush();
    expect(s1.result).toBe(true);
  });

  it("lets a session the user opened skip the queue", async () => {
    queue.enqueue(["s1", "s2"]);
    ask("s1");
    await flush();
    const s3 = ask("s3");
    await flush();
    expect(s3.result).toBe(true);
  });

  it("resolves a dropped waiting id with false and moves on", async () => {
    queue.enqueue(["s2", "s1", "s3"]);
    ask("s2");
    const s1 = ask("s1");
    const s3 = ask("s3");
    await flush();
    queue.drop("s1");
    await flush();
    expect(s1.result).toBe(false);
    queue.settled("s2");
    await flush();
    expect(s3.result).toBe(true);
  });

  it("reports waiting and in-flight ids through isQueued and queued", async () => {
    queue.enqueue(["s2", "s1"]);
    expect(queue.isQueued("s1")).toBe(true);
    expect([...queue.queued()].sort()).toEqual(["s1", "s2"]);
    ask("s2");
    await flush();
    expect(queue.isQueued("s2")).toBe(true);
    expect([...queue.queued()].sort()).toEqual(["s1", "s2"]);
    queue.drop("s2");
    expect(queue.isQueued("s2")).toBe(false);
    expect(queue.isQueued("s9")).toBe(false);
  });

  it("is no longer queued after it settles", async () => {
    queue.enqueue(["s2"]);
    ask("s2");
    await flush();
    queue.settled("s2");
    expect(queue.isQueued("s2")).toBe(false);
    expect(queue.queued()).toEqual([]);
  });

  it("ignores started and settled for an id that is not in flight", async () => {
    queue.enqueue(["s2", "s1"]);
    ask("s2");
    const s1 = ask("s1");
    await flush();
    queue.started("s1");
    queue.settled("s1");
    queue.settled("s9");
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS * 2);
    expect(s1.result).toBe("pending");
  });

  it("settles once: a second settled does not release a third id", async () => {
    queue.enqueue(["s2", "s1", "s3"]);
    ask("s2");
    ask("s1");
    const s3 = ask("s3");
    await flush();
    queue.settled("s2");
    await flush();
    queue.settled("s2");
    await flush();
    expect(s3.result).toBe("pending");
  });

  it("reports the waiting ids through onChange", async () => {
    const last = () => onChange.mock.calls[onChange.mock.calls.length - 1]?.[0];
    queue.enqueue(["s2", "s1", "s3"]);
    expect(last()).toEqual(["s2", "s1", "s3"]);
    ask("s2");
    await flush();
    expect(last()).toEqual(["s1", "s3"]);
    queue.drop("s1");
    expect(last()).toEqual(["s3"]);
  });
});
