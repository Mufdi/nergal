import { describe, expect, it } from "vitest";
import { createWindowShown, isHiddenProbe, onlyFocusGained } from "./windowShown";

async function flush() {
  for (let i = 0; i < 10; i++) await Promise.resolve();
}

function setup(initial: { minimized: boolean; focused: boolean }) {
  const state = { ...initial };
  const clock = { t: 0 };
  const windowEvents = new Set<() => void>();
  const shown = createWindowShown({
    documentHidden: () => true,
    onVisibilityChange: () => () => {},
    onWindowChange: (l) => {
      windowEvents.add(l);
      return () => windowEvents.delete(l);
    },
    isMinimized: isHiddenProbe({
      isMinimized: () => Promise.resolve(state.minimized),
      isFocused: () => Promise.resolve(state.focused),
    }),
    now: () => clock.t,
  });
  const focusChanged = onlyFocusGained(() => windowEvents.forEach((l) => l()));
  return { state, clock, shown, focusChanged };
}

describe("windowShown focus handling", () => {
  it("a focus loss while hidden keeps the flag false", async () => {
    const t = setup({ minimized: true, focused: false });

    t.focusChanged({ payload: false });
    await flush();

    expect(t.shown.isShown()).toBe(false);
  });

  it("a recheck while the window is unfocused keeps the flag false", async () => {
    const t = setup({ minimized: false, focused: false });

    t.shown.recheck();
    await flush();
    t.clock.t = 2000;
    t.shown.recheck();
    await flush();

    expect(t.shown.isShown()).toBe(false);
  });

  it("a focus gain with the window not minimized sets the flag", async () => {
    const t = setup({ minimized: false, focused: false });

    t.state.focused = true;
    t.focusChanged({ payload: true });
    await flush();

    expect(t.shown.isShown()).toBe(true);
  });

  it("a focus gain while still minimized leaves the flag false", async () => {
    const t = setup({ minimized: true, focused: true });

    t.focusChanged({ payload: true });
    await flush();

    expect(t.shown.isShown()).toBe(false);
  });
});
