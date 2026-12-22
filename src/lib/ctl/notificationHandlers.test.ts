import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import { notificationHandlers } from "@/lib/ctl/notificationHandlers";
import { appStore } from "@/stores/jotaiStore";
import { notificationHistoryAtom, type NotificationEntry } from "@/stores/notifications";

const entry = (n: number): NotificationEntry => ({
  id: `n${n}`,
  message: `toast ${n}`,
  type: "info",
  ts: 1000 + n,
});

type History = { entries: { message: string; type: string; ts: number }[] };

beforeEach(() => {
  appStore.set(notificationHistoryAtom, [entry(3), entry(2), entry(1)]);
});

describe("notification.history", () => {
  it("Read the history", async () => {
    const result = (await notificationHandlers["notification.history"]({ limit: 2 })) as History;

    expect(result.entries).toEqual([
      { message: "toast 3", type: "info", ts: 1003 },
      { message: "toast 2", type: "info", ts: 1002 },
    ]);
  });

  it("defaults to every entry when under 50", async () => {
    const result = (await notificationHandlers["notification.history"]({})) as History;

    expect(result.entries.map((e) => e.message)).toEqual(["toast 3", "toast 2", "toast 1"]);
  });

  it("caps the limit at 100", async () => {
    appStore.set(
      notificationHistoryAtom,
      Array.from({ length: 100 }, (_, i) => entry(200 - i)),
    );

    const result = (await notificationHandlers["notification.history"]({ limit: 500 })) as History;

    expect(result.entries).toHaveLength(100);
  });

  it("caps the default at 50", async () => {
    appStore.set(
      notificationHistoryAtom,
      Array.from({ length: 100 }, (_, i) => entry(200 - i)),
    );

    const result = (await notificationHandlers["notification.history"]({})) as History;

    expect(result.entries).toHaveLength(50);
  });
});

describe("notification.clear", () => {
  it("Clear", async () => {
    await notificationHandlers["notification.clear"]({});

    expect(appStore.get(notificationHistoryAtom)).toEqual([]);
    const result = (await notificationHandlers["notification.history"]({})) as History;
    expect(result.entries).toEqual([]);
  });
});
