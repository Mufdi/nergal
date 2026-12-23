import { beforeEach, describe, expect, it, vi } from "vitest";

const { listeners, toasts } = vi.hoisted(() => ({
  listeners: new Map<string, (payload: unknown) => void>(),
  toasts: [] as Array<{
    id?: string;
    message: string;
    description?: string;
    action?: { label: string; onClick: () => void };
  }>,
}));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: vi.fn(async (name: string, handler: (payload: unknown) => void) => {
    listeners.set(name, handler);
    return () => {};
  }),
}));
vi.mock("./toast", async () => {
  const { atom } = await import("jotai");
  return { toastsAtom: atom(null, (_get, _set, toast: (typeof toasts)[number]) => void toasts.push(toast)) };
});

import { appStore } from "./jotaiStore";
import { activityTimeLabel, agentActivityAtom, setupAgentActivityListeners, type AgentActivityEntry } from "./agentActivity";
import { activePanelViewAtom } from "./rightPanel";

const entry = (id: number, over: Partial<AgentActivityEntry> = {}): AgentActivityEntry & { read_only: boolean } => ({
  id,
  ts_ms: id,
  transport: "cli",
  caller_kind: "session",
  caller_session_id: "S1",
  caller_label: "api-fix",
  command: "theme.set",
  args_summary: "{}",
  destructive: false,
  confirmation: "not_needed",
  outcome: "ok",
  error_reason: null,
  duration_ms: 1,
  read_only: false,
  ...over,
});

beforeEach(async () => {
  listeners.clear();
  toasts.length = 0;
  appStore.set(agentActivityAtom, [entry(1)]);
  appStore.set(activePanelViewAtom, "git" as never);
  await setupAgentActivityListeners(appStore);
});

describe("agent activity listeners", () => {
  it("a mutating call toasts with a View button that opens the view with that entry first", () => {
    listeners.get("ctl:activity")?.(entry(2));

    expect(toasts).toHaveLength(1);
    expect(toasts[0]).toMatchObject({ message: "Agent: theme.set", description: "api-fix" });
    toasts[0].action?.onClick();
    expect(appStore.get(activePanelViewAtom)).toBe("agentactivity");
    expect(appStore.get(agentActivityAtom)[0].id).toBe(2);
  });

  it("every agent toast uses its own slot so it never replaces an Undo toast", async () => {
    listeners.get("ctl:activity")?.(entry(2, { command: "session.delete" }));
    listeners.get("ctl:activity")?.(entry(3, { outcome: "refused", error_reason: "confirmation_timeout" }));
    listeners.get("ctl:switch-changed")?.({
      caller_label: "api-fix",
      was_enabled: false,
      was_free_mode: false,
      enabled: true,
      free_mode: false,
    });
    listeners.get("ctl:notice")?.({ kind: "worktree_denied", caller_label: "api-fix", request_id: "R1", requester: "S2" });

    expect(toasts).toHaveLength(4);
    expect(new Set(toasts.map((t) => t.id))).toEqual(new Set(["agent-activity"]));
  });

  it("agent toasts keep the command name as written", () => {
    listeners.get("ctl:activity")?.(entry(2, { command: "keymap.reset-all" }));
    listeners.get("ctl:activity")?.(entry(3, { outcome: "refused", error_reason: "not_settable", caller_label: "title-check" }));

    expect(toasts.map((t) => t.message)).toEqual(["Agent: keymap.reset-all", "Agent refused: theme.set"]);
  });

  it("a switch change toasts the switch that changed", () => {
    listeners.get("ctl:switch-changed")?.({
      caller_label: "api-fix",
      was_enabled: true,
      was_free_mode: true,
      enabled: true,
      free_mode: false,
    });

    expect(toasts[0]).toMatchObject({ message: "Free mode disabled", description: "by api-fix" });
  });

  it("tells the user when an agent denies a request that is not its own", async () => {
    await setupAgentActivityListeners(appStore);

    listeners.get("ctl:notice")?.({
      kind: "worktree_denied",
      caller_label: "api-fix",
      request_id: "R1",
      requester: "S2",
    });

    expect(toasts[toasts.length - 1]?.message).toContain("denied a worktree request");
    expect(toasts[toasts.length - 1]?.description).toContain("api-fix");
    expect(toasts[toasts.length - 1]?.description).toContain("R1");
  });
});

describe("activityTimeLabel", () => {
  it("A row from an earlier day shows its date", () => {
    const ts = new Date(2026, 11, 19, 14, 5, 9).getTime();
    const now = new Date(2026, 11, 20, 10, 0, 0).getTime();
    expect(activityTimeLabel(ts, now)).toBe("2026-12-19 14:05:09");
  });

  it("a row from today shows the time only", () => {
    const ts = new Date(2026, 11, 20, 9, 0, 0).getTime();
    const now = new Date(2026, 11, 20, 10, 0, 0).getTime();
    expect(activityTimeLabel(ts, now)).toBe("09:00:00");
  });

  it("a row from just before midnight is dated once the day rolled over", () => {
    const ts = new Date(2026, 11, 19, 23, 59, 59).getTime();
    const now = new Date(2026, 11, 20, 0, 0, 1).getTime();
    expect(activityTimeLabel(ts, now)).toBe("2026-12-19 23:59:59");
  });
});
