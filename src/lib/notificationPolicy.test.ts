import { describe, expect, it } from "vitest";
import {
  LIMIT_MS,
  notificationKindFor,
  shouldNotify,
  type NotificationKind,
} from "./notificationPolicy";

const T0 = 1_000_000_000;

function decide(
  kind: NotificationKind,
  over: Partial<Parameters<typeof shouldNotify>[0]> = {},
) {
  return shouldNotify({
    kind,
    sessionId: "A",
    level: "waiting",
    focused: false,
    now: T0,
    lastSent: {},
    ...over,
  });
}

describe("shouldNotify level", () => {
  it("default level drops informational notifications", () => {
    expect(decide("info", { level: undefined }).send).toBe(false);
  });

  it("default level keeps a question", () => {
    expect(decide("input", { level: undefined }).send).toBe(true);
  });

  it("level none silences everything", () => {
    for (const kind of ["input", "attention", "plan", "idle", "info"] as const) {
      expect(decide(kind, { level: "none" }).send).toBe(false);
    }
  });

  it("level all notifies every kind", () => {
    for (const kind of ["input", "attention", "plan", "idle", "info"] as const) {
      expect(decide(kind, { level: "all" }).send).toBe(true);
    }
  });

  it("waiting level keeps input, attention, plan and idle", () => {
    for (const kind of ["input", "attention", "plan", "idle"] as const) {
      expect(decide(kind).send).toBe(true);
    }
  });

  it("unknown level acts as waiting", () => {
    expect(decide("info", { level: "loud" }).send).toBe(false);
    expect(decide("plan", { level: "loud" }).send).toBe(true);
  });
});

describe("shouldNotify focus", () => {
  it("focused window never notifies", () => {
    for (const kind of ["input", "attention", "plan", "idle", "info"] as const) {
      expect(decide(kind, { level: "all", focused: true }).send).toBe(false);
    }
  });

  it("focus read failure counts as unfocused", () => {
    expect(decide("input", { focused: null }).send).toBe(true);
  });

  it("a focused drop does not consume the window", () => {
    const dropped = decide("idle", { focused: true });
    expect(decide("idle", { lastSent: dropped.lastSent }).send).toBe(true);
  });
});

describe("shouldNotify per-session limit", () => {
  it("second idle within 5 minutes is dropped, one after sends", () => {
    const first = decide("idle");
    expect(first.send).toBe(true);
    const second = decide("idle", {
      now: T0 + 180_000,
      lastSent: first.lastSent,
    });
    expect(second.send).toBe(false);
    const third = decide("idle", {
      now: T0 + LIMIT_MS + 1_000,
      lastSent: second.lastSent,
    });
    expect(third.send).toBe(true);
  });

  it("a question passes the limit and does not reset the window", () => {
    const idle = decide("idle");
    const q = decide("input", { now: T0 + 60_000, lastSent: idle.lastSent });
    expect(q.send).toBe(true);
    expect(q.lastSent).toEqual(idle.lastSent);
    const again = decide("idle", { now: T0 + 120_000, lastSent: q.lastSent });
    expect(again.send).toBe(false);
  });

  it("attention and plan always pass and leave lastSent untouched", () => {
    const idle = decide("idle");
    for (const kind of ["attention", "plan"] as const) {
      const r = decide(kind, { now: T0 + 1_000, lastSent: idle.lastSent });
      expect(r.send).toBe(true);
      expect(r.lastSent).toEqual(idle.lastSent);
    }
  });

  it("Default level keeps a program notification", () => {
    expect(decide("program", { level: undefined }).send).toBe(true);
    expect(decide("program", { level: "waiting" }).send).toBe(true);
  });

  it("Program notification does not block an idle notification", () => {
    const program = decide("program", { level: "waiting" });
    const idle = decide("idle", {
      level: "waiting",
      now: T0 + 5_000,
      lastSent: program.lastSent,
    });
    expect(program.send).toBe(true);
    expect(idle.send).toBe(true);
  });

  it("an info notification does not block the idle one", () => {
    const info = decide("info", { level: "all" });
    expect(info.send).toBe(true);
    const idle = decide("idle", {
      level: "all",
      now: T0 + 120_000,
      lastSent: info.lastSent,
    });
    expect(idle.send).toBe(true);
  });

  it("an idle does not block an info notification", () => {
    const idle = decide("idle", { level: "all" });
    const info = decide("info", {
      level: "all",
      now: T0 + 1_000,
      lastSent: idle.lastSent,
    });
    expect(info.send).toBe(true);
  });

  it("info has its own 5 minute window", () => {
    const first = decide("info", { level: "all" });
    const second = decide("info", {
      level: "all",
      now: T0 + 60_000,
      lastSent: first.lastSent,
    });
    expect(second.send).toBe(false);
  });

  it("sessions do not share the window", () => {
    const a = decide("idle", { sessionId: "A" });
    const b = decide("idle", {
      sessionId: "B",
      now: T0 + 60_000,
      lastSent: a.lastSent,
    });
    expect(b.send).toBe(true);
  });

  it("two simultaneous idle events send one", () => {
    const first = decide("idle");
    const second = decide("idle", { lastSent: first.lastSent });
    expect([first.send, second.send]).toEqual([true, false]);
  });

  it("does not mutate the lastSent it receives", () => {
    const lastSent = {};
    decide("idle", { lastSent });
    expect(lastSent).toEqual({});
  });
});

describe("notificationKindFor", () => {
  it("Stop with background work stays silent", () => {
    expect(
      notificationKindFor({ event: "stop", backgroundTasks: [{ id: "bg1" }] }),
    ).toBeNull();
  });

  it("Stop with a mix of shell and agent stays silent", () => {
    expect(
      notificationKindFor({
        event: "stop",
        backgroundTasks: [{ id: "b1", command: "pnpm dev" }, { id: "bg2" }],
      }),
    ).toBeNull();
  });

  it("Stop with only a background shell notifies", () => {
    expect(
      notificationKindFor({
        event: "stop",
        backgroundTasks: [{ id: "b1", command: "pnpm dev" }],
      }),
    ).toBe("idle");
  });

  it("Stop without background work notifies", () => {
    expect(notificationKindFor({ event: "stop", backgroundTasks: [] })).toBe("idle");
  });

  it("Stop without background_tasks (Codex) is idle", () => {
    expect(notificationKindFor({ event: "stop" })).toBe("idle");
    expect(notificationKindFor({ event: "stop", backgroundTasks: null })).toBe("idle");
  });

  it("permission_prompt and agent_needs_input are attention", () => {
    for (const notificationType of ["permission_prompt", "agent_needs_input"]) {
      expect(notificationKindFor({ event: "notification", notificationType })).toBe(
        "attention",
      );
    }
  });

  it("auth_success and other notification types are info", () => {
    expect(
      notificationKindFor({ event: "notification", notificationType: "auth_success" }),
    ).toBe("info");
    expect(notificationKindFor({ event: "notification" })).toBe("info");
  });

  it("task, background agent and permission denied are info", () => {
    for (const event of ["task_completed", "background_agent", "permission_denied"] as const) {
      expect(notificationKindFor({ event })).toBe("info");
    }
  });

  it("plan is plan and question is input", () => {
    expect(notificationKindFor({ event: "plan" })).toBe("plan");
    expect(notificationKindFor({ event: "question" })).toBe("input");
  });
});
