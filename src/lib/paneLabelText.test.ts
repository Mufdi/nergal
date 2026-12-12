import { describe, expect, it } from "vitest";
import { paneLabelParts, paneLabelText, programTitle } from "./paneLabelText";
import type { Pane } from "./paneLayout";

const sessionPane: Pane = { id: "pane-0", sessionId: "s1", size: 50 };
const shellPane: Pane = { id: "pane-1", sessionId: null, shellId: "x1", size: 50 };
const emptyPane: Pane = { id: "pane-2", sessionId: null, size: 50 };

describe("paneLabelText", () => {
  it("labels a session pane with the session name", () => {
    expect(paneLabelText(sessionPane, "auth-fix")).toBe("auth-fix");
  });

  it("labels a shell pane Shell regardless of the last session name", () => {
    expect(paneLabelText(shellPane, "auth-fix")).toBe("Shell");
    expect(paneLabelText(shellPane, null)).toBe("Shell");
  });

  it("gives an empty pane no label", () => {
    expect(paneLabelText(emptyPane, null)).toBeNull();
  });
});

describe("paneLabelParts", () => {
  it("shows the program title after the session name", () => {
    expect(paneLabelParts(sessionPane, "auth-fix", "Fix login")).toEqual({
      name: "auth-fix",
      title: "Fix login",
    });
  });

  it("never replaces the session name with the title", () => {
    expect(paneLabelParts(sessionPane, "auth-fix", "vim").name).toBe("auth-fix");
  });

  it("gives a shell pane no title", () => {
    expect(paneLabelParts(shellPane, "auth-fix", "user@host: ~")).toEqual({
      name: "Shell",
      title: null,
    });
  });
});

describe("programTitle", () => {
  it.each([
    ["null", null],
    ["empty", ""],
    ["whitespace only", "   "],
    ["equal to the name", "auth-fix"],
    ["equal to the name after trimming", "  auth-fix  "],
    ["only control characters", "\u0007\u001b\u0000"],
  ])("hides a title that is %s", (_label, raw) => {
    expect(programTitle(raw, "auth-fix")).toBeNull();
  });

  it("strips controls, DEL, C1 and bidi characters", () => {
    expect(programTitle("a\u0000b\u0007c\u061Cd\u202Ee\u007Ff\u0085g", "n")).toBe("abcdefg");
  });

  it("caps the title at 200 code points", () => {
    expect(programTitle("x".repeat(250), "n")).toBe("x".repeat(200));
  });

  it("does not split an emoji when capping", () => {
    expect(programTitle("\u{1F600}".repeat(250), "n")).toBe("\u{1F600}".repeat(200));
  });
});
