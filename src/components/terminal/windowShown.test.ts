import { describe, expect, it, vi } from "vitest";
import { createWindowShown } from "./windowShown";

async function flush() {
  for (let i = 0; i < 10; i++) await Promise.resolve();
}

function setup(documentHidden: boolean) {
  const state = { hidden: documentHidden, minimized: false };
  const visibility = new Set<() => void>();
  const windowEvents = new Set<() => void>();
  const shown = createWindowShown({
    documentHidden: () => state.hidden,
    onVisibilityChange: (l) => {
      visibility.add(l);
      return () => visibility.delete(l);
    },
    onWindowChange: (l) => {
      windowEvents.add(l);
      return () => windowEvents.delete(l);
    },
    isMinimized: () => Promise.resolve(state.minimized),
  });
  const notified = vi.fn<() => void>();
  shown.subscribe(notified);
  return {
    state,
    shown,
    notified,
    visibilityChange: async () => {
      visibility.forEach((l) => l());
      await flush();
    },
    windowEvent: async () => {
      windowEvents.forEach((l) => l());
      await flush();
    },
  };
}

describe("windowShown", () => {
  it("starts hidden when the document is hidden and shown otherwise", () => {
    expect(setup(true).shown.isShown()).toBe(false);
    expect(setup(false).shown.isShown()).toBe(true);
  });

  it("clears the flag on visibilitychange to hidden and sets it, notifying once, on visible", async () => {
    const t = setup(false);

    t.state.hidden = true;
    await t.visibilityChange();
    expect(t.shown.isShown()).toBe(false);
    expect(t.notified).not.toHaveBeenCalled();

    t.state.hidden = false;
    await t.visibilityChange();
    expect(t.shown.isShown()).toBe(true);
    expect(t.notified).toHaveBeenCalledTimes(1);
  });

  it("a window event with the window not minimized shows it even while document.hidden stays true", async () => {
    const t = setup(true);

    await t.windowEvent();
    await t.windowEvent();

    expect(t.shown.isShown()).toBe(true);
    expect(t.notified).toHaveBeenCalledTimes(1);
  });

  it("a window event with the window minimized clears the flag without notifying", async () => {
    const t = setup(false);

    t.state.minimized = true;
    await t.windowEvent();

    expect(t.shown.isShown()).toBe(false);
    expect(t.notified).not.toHaveBeenCalled();
  });
});
