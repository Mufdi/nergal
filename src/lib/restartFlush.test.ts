import { beforeEach, describe, expect, it, vi } from "vitest";

const { events, listeners, invoke, finishDelete } = vi.hoisted(() => {
  const events: string[] = [];
  const listeners: Record<string, () => unknown> = {};
  const invoke = vi.fn(async (cmd: string) => {
    events.push(`invoke:${cmd}`);
  });
  const finishDelete: { current: () => void } = { current: () => {} };
  return { events, listeners, invoke, finishDelete };
});

vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: (event: string, handler: () => unknown) => {
    listeners[event] = handler;
    return Promise.resolve(() => {});
  },
}));
vi.mock("@/stores/pendingDeletes", () => ({
  hasPendingDeletes: () => true,
  flushPendingDeletes: () =>
    new Promise<void>((resolve) => {
      finishDelete.current = () => {
        events.push("delete-finished");
        resolve();
      };
    }),
}));
vi.mock("@/stores/layoutPersistence", () => ({
  hasPendingLayoutSave: () => false,
  flushLayoutSave: () => Promise.resolve(),
}));

import { listenBeforeRestart } from "./restartListener";

beforeEach(() => {
  events.length = 0;
  invoke.mockClear();
});

describe("app.restart notice", () => {
  it("Restart waits for a pending session delete", async () => {
    await listenBeforeRestart();
    const handled = Promise.resolve(listeners["app:before-restart"]());
    await Promise.resolve();

    expect(events).toEqual([]);

    finishDelete.current();
    await handled;

    await vi.waitFor(() => expect(events).toEqual(["delete-finished", "invoke:restart_ready"]));
  });
});
