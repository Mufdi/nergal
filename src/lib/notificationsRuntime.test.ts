import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn(async (_cmd: string, _args?: unknown) => undefined);
vi.mock("@/lib/tauri", () => ({ invoke: (...a: [string, unknown?]) => invokeMock(...a) }));
vi.mock("./tauri", () => ({ invoke: (...a: [string, unknown?]) => invokeMock(...a) }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ isFocused: () => Promise.resolve(false) }),
}));

import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { notificationKindFor } from "./notificationPolicy";
import { notify, pruneNotificationLimits } from "./notifications";

function sends() {
  return invokeMock.mock.calls.filter((c) => c[0] === "send_notification").length;
}

function setLevel(level: "all" | "waiting" | "none") {
  appStore.set(configAtom, { ...appStore.get(configAtom), notification_level: level });
}

describe("notify runtime", () => {
  beforeEach(() => {
    invokeMock.mockClear();
    setLevel("waiting");
    pruneNotificationLimits("s1");
  });

  it("two concurrent idle notifications send one", async () => {
    await Promise.all([notify("idle", "s1", "t", "b"), notify("idle", "s1", "t", "b")]);
    expect(sends()).toBe(1);
  });

  it("pruning a session lets idle send again", async () => {
    await notify("idle", "s1", "t", "b");
    await notify("idle", "s1", "t", "b");
    expect(sends()).toBe(1);
    pruneNotificationLimits("s1");
    await notify("idle", "s1", "t", "b");
    expect(sends()).toBe(2);
  });

  it("pruning clears both the idle and info windows", async () => {
    setLevel("all");
    await notify("idle", "s1", "t", "b");
    await notify("info", "s1", "t", "b");
    expect(sends()).toBe(2);
    pruneNotificationLimits("s1");
    await notify("idle", "s1", "t", "b");
    await notify("info", "s1", "t", "b");
    expect(sends()).toBe(4);
  });
});

describe("notificationKindFor malformed background_tasks", () => {
  it("non-object entries count as pending work without throwing", () => {
    expect(() =>
      notificationKindFor({ event: "stop", backgroundTasks: [null, 5, "x"] }),
    ).not.toThrow();
    expect(notificationKindFor({ event: "stop", backgroundTasks: [null, 5, "x"] })).toBeNull();
  });
});
