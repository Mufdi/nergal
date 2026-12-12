import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { settleOnAgentReady } from "@/lib/agentReady";
import { createLaunchQueue, type LaunchQueue } from "@/lib/launchQueue";
import type { GridUpdate } from "@/lib/types";
import { gridHasText, LaunchDroppedError, runGatedSpawn, type SpawnReport } from "./gatedSpawn";

const TIMEOUT_MS = 8000;

let queue: LaunchQueue;
let pending: Set<string>;

beforeEach(() => {
  vi.useFakeTimers();
  pending = new Set();
  queue = createLaunchQueue({
    timeoutMs: TIMEOUT_MS,
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
    onChange: () => {},
  });
});

afterEach(() => {
  vi.useRealTimers();
});

function grid(chars: string[]): GridUpdate {
  return {
    sessionId: "s",
    cols: chars.length,
    totalRows: 1,
    rows: [
      {
        index: 0,
        cells: chars.map((ch) => ({
          ch,
          fg: null,
          bg: null,
          bold: false,
          italic: false,
          underline: false,
          reverse: false,
          hyperlink: null,
        })),
      },
    ],
    cursor: { x: 0, y: 0, visible: true },
    title: null,
    scrollOffset: 0,
    isAltScreen: false,
    mouseTracking: false,
    viewportTop: 0,
    reflowEpoch: 0,
  };
}

const BLANK = grid([" ", " ", " "]);
const TEXT = grid([" ", "a", " "]);

function deferred() {
  let resolve!: () => void;
  const promise = new Promise<void>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function run(key: string, body: (report: SpawnReport) => Promise<void>, onFailure = vi.fn(), gated = true) {
  return runGatedSpawn({ key, gated, queue, pending, body, onFailure });
}

const flush = () => vi.advanceTimersByTimeAsync(0);

describe("runGatedSpawn", () => {
  it("runs the next body only after the previous one settles", async () => {
    queue.enqueue(["s1", "s2"]);
    const ran: string[] = [];
    void run("s1", async (r) => {
      ran.push("s1");
      r.started();
    });
    void run("s2", async () => {
      ran.push("s2");
    });
    await flush();
    expect(ran).toEqual(["s1"]);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    expect(ran).toEqual(["s1", "s2"]);
  });

  it("calls started on the queue when the body reports it", async () => {
    queue.enqueue(["s1"]);
    const started = vi.spyOn(queue, "started");
    await run("s1", async (r) => {
      expect(started).not.toHaveBeenCalled();
      r.started();
    });
    expect(started).toHaveBeenCalledWith("s1");
  });

  it("does not touch the queue when the spawn is not gated", async () => {
    const started = vi.spyOn(queue, "started");
    const turn = vi.spyOn(queue, "turn");
    let ran = false;
    await run(
      "s1",
      async (r) => {
        ran = true;
        r.started();
      },
      vi.fn(),
      false,
    );
    expect(ran).toBe(true);
    expect(turn).not.toHaveBeenCalled();
    expect(started).not.toHaveBeenCalled();
  });

  it("drops the key and releases the next id when the body throws before started", async () => {
    queue.enqueue(["s1", "s2"]);
    const onFailure = vi.fn();
    const boom = new Error("no canvas");
    void run(
      "s1",
      async () => {
        throw boom;
      },
      onFailure,
    );
    let s2Ran = false;
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    expect(onFailure).toHaveBeenCalledTimes(1);
    expect(onFailure).toHaveBeenCalledWith(boom);
    expect(s2Ran).toBe(true);
  });

  it("drops the key when the body throws after started", async () => {
    queue.enqueue(["s1", "s2"]);
    const onFailure = vi.fn();
    void run(
      "s1",
      async (r) => {
        r.started();
        throw new Error("attach failed");
      },
      onFailure,
    );
    let s2Ran = false;
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    expect(onFailure).toHaveBeenCalledTimes(1);
    expect(s2Ran).toBe(true);
  });

  it("never runs the body or reports a failure for a dropped waiting id", async () => {
    queue.enqueue(["s1", "s2"]);
    void run("s1", async (r) => r.started());
    const onFailure = vi.fn();
    let ran = false;
    const second = run(
      "s2",
      async () => {
        ran = true;
      },
      onFailure,
    );
    await flush();
    queue.drop("s2");
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    await second;
    expect(ran).toBe(false);
    expect(onFailure).not.toHaveBeenCalled();
    expect(pending.has("s2")).toBe(false);
  });

  it("does not start a session dropped after its turn", async () => {
    queue.enqueue(["s1", "s2"]);
    const gate = deferred();
    const onFailure = vi.fn();
    let reachedStart = false;
    const first = run(
      "s1",
      async (r) => {
        await gate.promise;
        r.checkLive();
        reachedStart = true;
      },
      onFailure,
    );
    let s2Ran = false;
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    queue.drop("s1");
    gate.resolve();
    await first;
    await flush();
    expect(reachedStart).toBe(false);
    expect(onFailure).not.toHaveBeenCalled();
    expect(s2Ran).toBe(true);
  });

  it("throws LaunchDroppedError from checkLive after a drop", async () => {
    queue.enqueue(["s1"]);
    let thrown: unknown = null;
    await run("s1", async (r) => {
      queue.drop("s1");
      try {
        r.checkLive();
      } catch (err) {
        thrown = err;
        throw err;
      }
    });
    expect(thrown).toBeInstanceOf(LaunchDroppedError);
  });

  it("lets checkLive pass for a live queued id and for an id that is not enqueued", async () => {
    queue.enqueue(["s1"]);
    const reached: string[] = [];
    await run("s1", async (r) => {
      r.checkLive();
      reached.push("s1");
    });
    await run("s9", async (r) => {
      r.checkLive();
      reached.push("s9");
    });
    expect(reached).toEqual(["s1", "s9"]);
  });

  it("reports any other error once through onFailure", async () => {
    const onFailure = vi.fn();
    const err = new Error("spawn failed");
    await run(
      "s1",
      async () => {
        throw err;
      },
      onFailure,
    );
    expect(onFailure).toHaveBeenCalledTimes(1);
    expect(onFailure).toHaveBeenCalledWith(err);
  });

  it("never settles on output and settles once on the agent-ready signal", async () => {
    queue.enqueue(["s1", "s2"]);
    const settled = vi.spyOn(queue, "settled");
    let s2Ran = false;
    void run("s1", async (r) => {
      r.started();
      r.output(BLANK);
      r.output(TEXT);
      r.output(TEXT);
    });
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    expect(settled).not.toHaveBeenCalled();
    expect(s2Ran).toBe(false);
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s1" });
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s1" });
    await flush();
    expect(settled).toHaveBeenCalledWith("s1");
    expect(s2Ran).toBe(true);
  });

  it("makes a second spawn of the same key during the wait a no-op", async () => {
    queue.enqueue(["s1", "s2"]);
    void run("s1", async (r) => r.started());
    let runs = 0;
    const body = async () => {
      runs += 1;
    };
    void run("s2", body);
    await flush();
    await run("s2", body);
    expect(runs).toBe(0);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    expect(runs).toBe(1);
  });

  it("reports queued only for an id that is enqueued", async () => {
    queue.enqueue(["s1"]);
    const seen: Record<string, boolean> = {};
    await run("s1", async (r) => {
      seen.s1 = r.queued;
    });
    await run("s9", async (r) => {
      seen.s9 = r.queued;
    });
    expect(seen).toEqual({ s1: true, s9: false });
  });
});

describe("gridHasText", () => {
  it("is false when every cell is a space", () => {
    expect(gridHasText(BLANK)).toBe(false);
  });

  it("is true with one non-space cell", () => {
    expect(gridHasText(TEXT)).toBe(true);
  });
});
