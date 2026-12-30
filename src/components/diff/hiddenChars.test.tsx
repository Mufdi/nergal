// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { withHiddenMarks } from "@/components/diff/HiddenChars";

function marksOf(text: string) {
  const { container } = render(<>{withHiddenMarks(text)}</>);
  expect(container.textContent).toBe(text);
  return [...container.querySelectorAll("[data-hidden-char]")].map((el) => el.getAttribute("data-hidden-char"));
}

describe("Characters without a visible shape show as marks", () => {
  it.each([
    ["U+034F", "\u034f"],
    ["U+115F", "\u115f"],
    ["U+1160", "\u1160"],
    ["U+17B4", "\u17b4"],
    ["U+17B5", "\u17b5"],
    ["U+2028", "\u2028"],
    ["U+2029", "\u2029"],
    ["U+2800", "\u2800"],
    ["U+3164", "\u3164"],
    ["U+FFA0", "\uffa0"],
    ["U+FE0F", "\ufe0f"],
    ["U+FE00", "\ufe00"],
    ["U+E0100", "\u{e0100}"],
    ["U+E01EF", "\u{e01ef}"],
    ["U+0000", "\u0000"],
    ["U+0008", "\u0008"],
    ["U+000D", "\r"],
    ["U+001B", "\u001b"],
    ["U+007F", "\u007f"],
    ["U+0085", "\u0085"],
  ])("%s", (name, char) => {
    expect(marksOf(`{ a, ${char} }`)).toEqual([name]);
  });

  it("not a tab, nor the selector that is part of an emoji", () => {
    expect(marksOf("\ta \u2764\ufe0f \u2600\ufe0e 1\ufe0f\u20e3 \u{1f44d}\u{1f3fd} \u6f22\u5b57")).toEqual([]);
  });

  it("a second selector after an emoji", () => {
    expect(marksOf("\u2764\ufe0f\ufe0f\ufe01")).toEqual(["U+FE0F", "U+FE01"]);
  });
});
