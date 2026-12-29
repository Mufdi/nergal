// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { isButtonByKeyboard } from "@/lib/keyboardFocus";

function button(): HTMLButtonElement {
  const el = document.createElement("button");
  el.innerHTML = "<span>label</span>";
  document.body.append(el);
  // As WebKitGTK does: any focused button matches, whatever put the focus there.
  Object.defineProperty(el, "matches", { value: () => document.activeElement === el });
  return el;
}

const press = (el: Element) => el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));

describe("isButtonByKeyboard", () => {
  afterEach(() => document.body.replaceChildren());

  it("is true for a button that the keyboard reached", () => {
    const el = button();
    el.focus();
    expect(isButtonByKeyboard(el)).toBe(true);
    expect(isButtonByKeyboard(null)).toBe(false);
  });

  it("is false for a button that the mouse pressed, also through its icon", () => {
    const el = button();
    press(el.firstElementChild!);
    el.focus();
    expect(isButtonByKeyboard(el)).toBe(false);
  });

  it("is true again when the focus comes back from another button", () => {
    const [first, second] = [button(), button()];
    press(first);
    first.focus();
    second.focus();
    first.focus();
    expect(isButtonByKeyboard(first)).toBe(true);
  });
});
