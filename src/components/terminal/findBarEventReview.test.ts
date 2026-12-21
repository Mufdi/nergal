import { describe, expect, it, vi } from "vitest";
import {
  barHasFocus,
  closeFindAndRefocus,
  findBarKeyAction,
  findHostMouseDown,
  findZoneTarget,
  scrollIndicatorTop,
} from "./findBarEvent";

describe("find bar key routing", () => {
  it("maps the bar keys by event.code and Shift", () => {
    expect(findBarKeyAction({ code: "Enter", shiftKey: false }, true)).toBe("next");
    expect(findBarKeyAction({ code: "NumpadEnter", shiftKey: true }, true)).toBe("previous");
    expect(findBarKeyAction({ code: "Escape", shiftKey: false }, true)).toBe("close");
    expect(findBarKeyAction({ code: "Tab", shiftKey: true }, true)).toBe("cycle");
    expect(findBarKeyAction({ code: "KeyA", shiftKey: false }, true)).toBeNull();
  });
});

describe("click on the bar", () => {
  it("sets the zone and pane before it asks to keep the focus, and stops the event", () => {
    const calls: string[] = [];
    findHostMouseDown(
      { stopPropagation: () => calls.push("stop") },
      { onHostMouseDown: () => calls.push("zone"), requestFocus: () => calls.push("focus") },
    );
    expect(calls).toEqual(["stop", "zone", "focus"]);
  });

  it("targets the pane of a center terminal and only the zone of a quake one", () => {
    expect(findZoneTarget("center", "sess-1")).toEqual({ paneKey: "sess-1", zone: "terminal" });
    expect(findZoneTarget("quake", "sess-1")).toEqual({ paneKey: null, zone: "quake" });
  });
});

describe("Escape in the bar", () => {
  it("closes the find state and then gives the textarea the focus", () => {
    const order: string[] = [];
    const focus = vi.fn(() => order.push("focus"));
    closeFindAndRefocus({ close: () => order.push("close") }, { focus });
    expect(order).toEqual(["close", "focus"]);
    expect(focus).toHaveBeenCalledWith({ preventScroll: true });
  });

  it("still refocuses when the entry never opened a bar", () => {
    const focus = vi.fn();
    closeFindAndRefocus(undefined, { focus });
    expect(focus).toHaveBeenCalledOnce();
  });
});

describe("scroll indicator with the bar", () => {
  it("moves below the bar while it is open", () => {
    expect(scrollIndicatorTop(true)).toBe("44px");
    expect(scrollIndicatorTop(false)).toBe("8px");
  });
});

describe("bar focus guard", () => {
  it("is off for a hidden terminal even when its input is still the active element", () => {
    expect(barHasFocus(false, true)).toBe(false);
    expect(barHasFocus(true, true)).toBe(true);
    expect(barHasFocus(true, false)).toBe(false);
  });
});
