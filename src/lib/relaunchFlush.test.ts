import { beforeEach, describe, expect, it, vi } from "vitest";

const { events, relaunch, finishDelete } = vi.hoisted(() => {
  const events: string[] = [];
  const relaunch = vi.fn(async () => {
    events.push("relaunch");
  });
  const finishDelete: { current: () => void } = { current: () => {} };
  return { events, relaunch, finishDelete };
});

vi.mock("@tauri-apps/plugin-process", () => ({ relaunch }));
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

import { relaunchAfterFlush } from "./relaunchApp";

beforeEach(() => {
  events.length = 0;
  relaunch.mockClear();
});

describe("Relaunch after an update", () => {
  it("Relaunch button saves pending deletes first", async () => {
    const done = relaunchAfterFlush();
    await Promise.resolve();

    expect(relaunch).not.toHaveBeenCalled();

    finishDelete.current();
    await done;

    expect(events).toEqual(["delete-finished", "relaunch"]);
  });
});
