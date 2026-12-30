// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { keepWheelVertical } from "@/lib/wheelOverBar";

let page: HTMLElement;
let block: HTMLElement;
let detach: (() => void) | undefined;

beforeEach(() => {
  page = document.createElement("div");
  page.setAttribute("data-scrollable", "");
  block = document.createElement("div");
  page.append(block);
  document.body.append(page);
  Object.defineProperty(block, "clientHeight", { value: 90 });
  block.getBoundingClientRect = () => new DOMRect(0, 100, 300, 100);
  detach = keepWheelVertical(block);
});
afterEach(() => {
  detach?.();
  page.remove();
});

function wheel(init: WheelEventInit) {
  const event = new WheelEvent("wheel", { bubbles: true, cancelable: true, ...init });
  // happy-dom drops the mouse fields of a wheel event.
  for (const key of ["clientY", "shiftKey", "ctrlKey"] as const) {
    Object.defineProperty(event, key, { value: init[key] ?? false });
  }
  block.dispatchEvent(event);
  return event.defaultPrevented;
}

describe("Wheel over the horizontal scrollbar of a block", () => {
  it("moves the page down instead of the block sideways", () => {
    expect(wheel({ clientY: 195, deltaY: 40 })).toBe(true);
    expect(page.scrollTop).toBe(40);
  });

  it("leaves the wheel over the code, a sideways wheel and a zoom to the browser", () => {
    expect(wheel({ clientY: 150, deltaY: 40 })).toBe(false);
    expect(wheel({ clientY: 195, deltaX: 40 })).toBe(false);
    expect(wheel({ clientY: 195, deltaY: 40, shiftKey: true })).toBe(false);
    expect(wheel({ clientY: 195, deltaY: 40, ctrlKey: true })).toBe(false);
    expect(page.scrollTop).toBe(0);
  });
});
