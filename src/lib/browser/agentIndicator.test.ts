import { describe, expect, it } from "vitest";
import { indicatorView } from "./agentIndicator";

const T0 = 1_000_000;
const active = { enabled: true, state: "active" as const, lastActionAt: T0 };

describe("indicatorView", () => {
  it("Indicator during an action: pill, strip and chip are shown while active", () => {
    const view = indicatorView(active, T0 + 100);

    expect([view.pill, view.strip, view.chip]).toEqual([true, true, true]);
  });

  it("keeps the indicator for 3 seconds after the last action", () => {
    const view = indicatorView({ ...active, state: "idle" }, T0 + 2_900);

    expect([view.pill, view.strip, view.chip]).toEqual([true, true, true]);
  });

  it("hides the indicator at 3.1 seconds", () => {
    const view = indicatorView({ ...active, state: "idle" }, T0 + 3_100);

    expect([view.pill, view.strip, view.chip]).toEqual([false, false, false]);
  });

  it("Indicator with the panel hidden: the view never depends on the panel, so the chip is shown", () => {
    const view = indicatorView(active, T0);

    expect(view.chip).toBe(true);
  });

  it("Permission on but idle: nothing is shown", () => {
    const view = indicatorView({ enabled: true, state: "idle", lastActionAt: 0 }, T0);

    expect([view.pill, view.strip, view.chip]).toEqual([false, false, false]);
    expect(view.notice).toBeNull();
  });

  it("has no waiting state and a permission that is off shows nothing even when active", () => {
    const view = indicatorView({ ...active, enabled: false }, T0);

    expect(view.label).not.toMatch(/waiting/i);
    expect([view.pill, view.strip, view.chip]).toEqual([false, false, false]);
  });

  it("Held dialog is shown to the user", () => {
    const view = indicatorView({ ...active, dialog: { kind: "confirm", message: "Delete?" } }, T0);

    expect(view.notice).toBe("A page dialog is held for the agent: Delete?");
  });
});
