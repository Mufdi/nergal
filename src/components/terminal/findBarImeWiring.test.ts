import { describe, expect, it } from "vitest";
import { findBarKeyAction, findBarKeyInput } from "./findBarEvent";

const enter = (keyCode: number, isComposing?: boolean) => ({
  code: "Enter",
  shiftKey: false,
  keyCode,
  nativeEvent: { isComposing },
});

describe("find bar IME wiring", () => {
  it("Enter pressed while an input method is composing SHALL NOT navigate (native isComposing)", () => {
    expect(findBarKeyAction(findBarKeyInput(enter(13, true)), true)).toBeNull();
  });

  it("Enter pressed while an input method is composing SHALL NOT navigate (keyCode 229 after compositionend)", () => {
    expect(findBarKeyAction(findBarKeyInput(enter(229, false)), true)).toBeNull();
  });

  it("a plain Enter still navigates to the next match", () => {
    expect(findBarKeyAction(findBarKeyInput(enter(13, false)), true)).toBe("next");
  });
});
