import { describe, expect, it } from "vitest";
import { shortcutCombos } from "./items";

const leader = { keys: "ctrl+space", fallback: "ctrl+space" };

describe("shortcutCombos", () => {
  it.each(["ctrl+constructor", "ctrl+toString", "meta+g", "ctrl+}g", "leader g"])("leaves %s unbound", (keys) => {
    expect(shortcutCombos({ keys, fallback: "ctrl+g" }, { keys: "ctrl+__proto__", fallback: "ctrl+space" })).toBeNull();
  });

  it("keeps a registry default that the key table cannot read", () => {
    expect(shortcutCombos({ keys: "ctrl+}", fallback: "ctrl+}" }, leader)).toEqual(["ctrl+}"]);
  });

  it("does not take a chord as the leader", () => {
    expect(shortcutCombos({ keys: "leader x", fallback: "ctrl+space" }, leader)).toEqual(["ctrl+space", "x"]);
    expect(shortcutCombos({ keys: "leader b", fallback: "leader b" }, { keys: "leader x", fallback: "ctrl+space" })).toBeNull();
  });
});
