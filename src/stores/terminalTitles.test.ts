import { beforeEach, describe, expect, it } from "vitest";
import { appStore } from "./jotaiStore";
import {
  clearTerminalTitle,
  programTitleTarget,
  setTerminalTitle,
  terminalTitleAtomFor,
  terminalTitlesAtom,
} from "./terminalTitles";

beforeEach(() => {
  for (const id of ["S1", "S2"]) clearTerminalTitle(id);
});

describe("programTitleTarget", () => {
  it.each([
    ["S1", "S1"],
    ["S1::x1", null],
    ["free::x9", null],
  ])("maps entry key %s to %s", (key, expected) => {
    expect(programTitleTarget(key)).toBe(expected);
  });
});

describe("terminal title store", () => {
  it("stores a title and leaves the atom untouched when the value is equal", () => {
    setTerminalTitle("S1", "vim");
    const before = appStore.get(terminalTitlesAtom);
    setTerminalTitle("S1", "vim");
    expect(appStore.get(terminalTitlesAtom)).toBe(before);
    expect(appStore.get(terminalTitleAtomFor("S1"))).toBe("vim");
  });

  it("removes the key and the memoized atom on clear", () => {
    setTerminalTitle("S1", "vim");
    const atomBefore = terminalTitleAtomFor("S1");
    expect(terminalTitleAtomFor("S1")).toBe(atomBefore);

    clearTerminalTitle("S1");
    expect(appStore.get(terminalTitlesAtom)).not.toHaveProperty("S1");
    expect(terminalTitleAtomFor("S1")).not.toBe(atomBefore);
  });

  it("does not notify the owner of S2 when the title of S1 changes", () => {
    setTerminalTitle("S2", "htop");
    let notifications = 0;
    const unsubscribe = appStore.sub(terminalTitleAtomFor("S2"), () => {
      notifications += 1;
    });
    setTerminalTitle("S1", "vim");
    unsubscribe();
    expect(notifications).toBe(0);
    expect(appStore.get(terminalTitleAtomFor("S2"))).toBe("htop");
  });
});
