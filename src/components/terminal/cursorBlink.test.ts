import { describe, expect, it, vi } from "vitest";
import { BLINK_MS, createCursorBlink } from "./cursorBlink";

function setup(initialShouldRun = true) {
  let now = 0;
  let nextId = 1;
  const running = new Map<number, { fn: () => void; due: number }>();
  let allowed = initialShouldRun;
  const repaint = vi.fn<() => void>();
  const setIntervalSpy = vi.fn((fn: () => void, ms: number) => {
    const id = nextId++;
    running.set(id, { fn, due: now + ms });
    return id;
  });
  const blink = createCursorBlink({
    shouldRun: () => allowed,
    repaint,
    setInterval: setIntervalSpy,
    clearInterval: (id) => {
      running.delete(id);
    },
  });
  function advanceTo(target: number) {
    for (;;) {
      const next = [...running.values()].filter((t) => t.due <= target).sort((a, b) => a.due - b.due)[0];
      if (!next) break;
      now = next.due;
      next.due += BLINK_MS;
      next.fn();
    }
    now = target;
  }
  return {
    blink,
    repaint,
    setIntervalSpy,
    advanceTo,
    activeIntervals: () => running.size,
    allow: (value: boolean) => {
      allowed = value;
    },
  };
}

describe("createCursorBlink", () => {
  it("toggles the phase at 530 ms boundaries", () => {
    const t = setup();
    t.blink.reconcile(true);
    const phases: boolean[] = [];
    for (const at of [529, 530, 1059, 1060]) {
      t.advanceTo(at);
      phases.push(t.blink.visible());
    }
    expect(phases).toEqual([true, false, false, true]);
  });

  it.each([
    ["the pane has no input focus", "focus"],
    ["reduced motion matches", "reduced-motion"],
    ["the cursor is not visible", "cursor-hidden"],
  ])("creates no interval and stays visible when %s", (_name, _id) => {
    const t = setup(false);
    t.blink.reconcile(true);
    t.advanceTo(530);
    expect(t.setIntervalSpy).not.toHaveBeenCalled();
    expect(t.blink.visible()).toBe(true);
  });

  it("restarts the interval on activity and shows the cursor", () => {
    const t = setup();
    t.blink.reconcile(true);
    t.advanceTo(500);
    t.blink.activity();
    t.advanceTo(1029);
    const before = t.blink.visible();
    t.advanceTo(1030);
    expect([before, t.blink.visible()]).toEqual([true, false]);
  });

  it("activity on a stopped scheduler creates no interval and does not repaint", () => {
    const t = setup();
    t.blink.activity();
    expect(t.setIntervalSpy).not.toHaveBeenCalled();
    expect(t.repaint).not.toHaveBeenCalled();
  });

  it("stopping during the hidden phase shows the cursor with one repaint", () => {
    const t = setup();
    t.blink.reconcile(true);
    t.advanceTo(530);
    expect(t.blink.visible()).toBe(false);
    t.repaint.mockClear();

    t.blink.stop();

    expect(t.blink.visible()).toBe(true);
    expect(t.repaint).toHaveBeenCalledTimes(1);
    expect(t.activeIntervals()).toBe(0);
  });

  it("a tick that finds the pane gone stops the timer, shows the cursor and repaints once", () => {
    const t = setup();
    t.blink.reconcile(true);
    t.advanceTo(530);
    t.repaint.mockClear();

    t.allow(false);
    t.advanceTo(1060);

    expect(t.activeIntervals()).toBe(0);
    expect(t.blink.visible()).toBe(true);
    expect(t.repaint).toHaveBeenCalledTimes(1);
  });

  it("re-showing a pane resumes the blink on reconcile with no focus event", () => {
    const t = setup(false);
    t.blink.reconcile(true);
    expect(t.activeIntervals()).toBe(0);

    t.allow(true);
    t.blink.reconcile(true);
    t.advanceTo(530);

    expect(t.activeIntervals()).toBe(1);
    expect(t.blink.visible()).toBe(false);
  });

  it("disposing clears the timer without a repaint, even in the hidden phase", () => {
    const t = setup();
    t.blink.reconcile(true);
    t.advanceTo(530);
    t.repaint.mockClear();
    expect(t.activeIntervals()).toBe(1);

    t.blink.dispose();
    t.advanceTo(5000);

    expect(t.activeIntervals()).toBe(0);
    expect(t.repaint).not.toHaveBeenCalled();
  });

  it("a second reconcile while running creates no second interval", () => {
    const t = setup();
    t.blink.reconcile(true);
    t.blink.reconcile(true);
    expect(t.setIntervalSpy).toHaveBeenCalledTimes(1);
    expect(t.activeIntervals()).toBe(1);
  });
});
