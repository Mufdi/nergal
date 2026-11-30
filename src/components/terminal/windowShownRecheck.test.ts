import { describe, expect, it } from "vitest";
import { createWindowShown } from "./windowShown";

async function flush() {
  for (let i = 0; i < 10; i++) await Promise.resolve();
}

function setup(minimizedResponses: Array<() => Promise<boolean>>) {
  const clock = { t: 0 };
  const windowEvents = new Set<() => void>();
  let calls = 0;
  const shown = createWindowShown({
    documentHidden: () => true,
    onVisibilityChange: () => () => {},
    onWindowChange: (l) => {
      windowEvents.add(l);
      return () => windowEvents.delete(l);
    },
    isMinimized: () => {
      const next = minimizedResponses[Math.min(calls, minimizedResponses.length - 1)];
      calls++;
      return next();
    },
    now: () => clock.t,
  });
  return { clock, shown, calls: () => calls, fire: () => windowEvents.forEach((l) => l()) };
}

describe("windowShown recheck", () => {
  it("recovers a false flag by querying the window, at most once per second", async () => {
    const t = setup([() => Promise.resolve(true), () => Promise.resolve(false)]);
    let notified = 0;
    t.shown.subscribe(() => notified++);

    t.shown.recheck();
    await flush();
    expect(t.shown.isShown()).toBe(false);
    expect(t.calls()).toBe(1);

    t.clock.t = 500;
    t.shown.recheck();
    await flush();
    expect(t.calls()).toBe(1);

    t.clock.t = 1000;
    t.shown.recheck();
    await flush();
    expect(t.shown.isShown()).toBe(true);
    expect(notified).toBe(1);
  });

  it("does nothing while the flag is already true", async () => {
    const t = setup([() => Promise.resolve(false)]);
    t.shown.recheck();
    await flush();
    t.clock.t = 5000;
    t.shown.recheck();
    await flush();
    expect(t.calls()).toBe(1);
  });

  it("applies only the latest response when queries resolve out of order", async () => {
    let resolveFirst: (v: boolean) => void = () => {};
    const t = setup([
      () => new Promise<boolean>((r) => (resolveFirst = r)),
      () => Promise.resolve(false),
    ]);
    t.fire();
    t.fire();
    resolveFirst(true);
    await flush();
    await flush();
    expect(t.shown.isShown()).toBe(true);
  });

  it("coalesces a burst of window events into one in-flight query plus one follow-up", async () => {
    let resolveFirst: (v: boolean) => void = () => {};
    const t = setup([() => new Promise<boolean>((r) => (resolveFirst = r)), () => Promise.resolve(false)]);
    for (let i = 0; i < 20; i++) t.fire();
    expect(t.calls()).toBe(1);
    resolveFirst(false);
    await flush();
    expect(t.calls()).toBe(2);
  });
});
