import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { settleOnAgentReady } from "@/lib/agentReady";
import { createLaunchQueue, type LaunchQueue } from "@/lib/launchQueue";
import type { GridUpdate } from "@/lib/types";
import { runGatedSpawn, type GatedSpawnOptions, type SpawnReport } from "./gatedSpawn";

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

const SHELL_PROMPT: GridUpdate = {
  sessionId: "s",
  cols: 3,
  totalRows: 1,
  rows: [
    {
      index: 0,
      cells: ["$", " ", " "].map((ch) => ({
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
  cursor: { x: 1, y: 0, visible: true },
  title: null,
  scrollOffset: 0,
  isAltScreen: false,
  mouseTracking: false,
  viewportTop: 0,
  reflowEpoch: 0,
};

function run(key: string, body: (report: SpawnReport) => Promise<void>, onFailure = vi.fn()) {
  return runGatedSpawn({ key, gated: true, queue, pending, body, onFailure });
}

const flush = () => vi.advanceTimersByTimeAsync(0);

describe("the queue settles on the agent, not on terminal output", () => {
  it("does not release the next id when the shell prompt reaches the grid", async () => {
    queue.enqueue(["s1", "s2"]);
    let s2Ran = false;
    void run("s1", async (r) => {
      r.started();
      r.output(SHELL_PROMPT);
    });
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    expect(s2Ran).toBe(false);
  });

  it("releases the next id on the agent-ready signal before the timeout", async () => {
    queue.enqueue(["s1", "s2"]);
    let s2Ran = false;
    void run("s1", async (r) => {
      r.started();
      r.output(SHELL_PROMPT);
    });
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    expect(s2Ran).toBe(false);
    settleOnAgentReady(queue, { event_type: "session_start", nergal_session_id: "s1" });
    await flush();
    expect(s2Ran).toBe(true);
  });

  it("still releases the next id by the timeout after started when no signal arrives", async () => {
    queue.enqueue(["s1", "s2"]);
    let s2Ran = false;
    void run("s1", async (r) => r.started());
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    expect(s2Ran).toBe(false);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    expect(s2Ran).toBe(true);
  });
});

describe("a stale request for a claimed id", () => {
  it("neither drops the claimed id nor reports a failure when its turn resolves false while the id is still queued", async () => {
    const drop = vi.fn();
    const fake: GatedSpawnOptions["queue"] = {
      ...queue,
      isQueued: () => true,
      claimNow: () => false,
      turn: () => Promise.resolve(false),
      drop,
    };
    const onFailure = vi.fn();
    let ran = false;
    await runGatedSpawn({
      key: "s1",
      gated: true,
      queue: fake,
      pending,
      body: async () => {
        ran = true;
      },
      onFailure,
    });
    expect(ran).toBe(false);
    expect(drop).not.toHaveBeenCalled();
    expect(onFailure).not.toHaveBeenCalled();
    expect(pending.has("s1")).toBe(false);
  });
});

describe("a drop while the agent is starting", () => {
  it("keeps the next id waiting until the start of the dropped id resolves", async () => {
    queue.enqueue(["s1", "s2"]);
    let resolveStart!: () => void;
    const starting = new Promise<void>((r) => {
      resolveStart = r;
    });
    const first = run("s1", async (r) => {
      r.checkLive();
      await starting;
      r.started();
    });
    let s2Ran = false;
    void run("s2", async () => {
      s2Ran = true;
    });
    await flush();
    queue.drop("s1");
    await flush();
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS * 2);
    expect(s2Ran).toBe(false);
    resolveStart();
    await first;
    await flush();
    expect(s2Ran).toBe(true);
  });
});
