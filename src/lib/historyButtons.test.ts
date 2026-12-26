// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { blockHistoryButtons } from "./historyButtons";

it("The mouse Back button never leaves the interface", () => {
  blockHistoryButtons();
  const prevented = (button: number) => {
    const event = new MouseEvent("mouseup", { button, bubbles: true, cancelable: true });
    document.body.dispatchEvent(event);
    return event.defaultPrevented;
  };

  expect([0, 1, 2, 3, 4].map(prevented)).toEqual([false, false, false, true, true]);
});
