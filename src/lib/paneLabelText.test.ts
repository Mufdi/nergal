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

  it("Empty pane shows no label", () => {
    expect(paneLabelText(emptyPane, null)).toBeNull();
  });
});

describe("title", () => {
  it("Title reaches the label", () => {
    expect(paneLabelParts(sessionPane, "api", "\u2733 Fix login")).toEqual({
      name: "api",
      title: "\u2733 Fix login",
    });
  });
});

describe("renaming", () => {
  it("Rename updates the label", () => {
    expect(paneLabelText(sessionPane, "api")).toBe("api");
    expect(paneLabelText(sessionPane, "api-v2")).toBe("api-v2");
    expect(paneLabelParts(sessionPane, "api-v2", "vim")).toEqual({ name: "api-v2", title: "vim" });
  });
});

describe("paneLabelParts", () => {
  it("Program title shows after the name", () => {
    expect(paneLabelParts(sessionPane, "auth-fix", "Fix login")).toEqual({
      name: "auth-fix",
      title: "Fix login",
    });
  });

  it("Title never replaces the name", () => {
    expect(paneLabelParts(sessionPane, "auth-fix", "vim").name).toBe("auth-fix");
  });

  it("Shell pane shows no title", () => {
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

  it("Empty or equal title is hidden", () => {
    expect(paneLabelParts(sessionPane, "api", "api")).toEqual({ name: "api", title: null });
    expect(paneLabelParts(sessionPane, "api", "")).toEqual({ name: "api", title: null });
  });

  it("Title is sanitized and capped", () => {
    const title = programTitle(`a\u001b[31mb\u202E${"x".repeat(300)}`, "n");

    expect(title).not.toMatch(/[\u0000-\u001F\u202E]/);
    expect(Array.from(title ?? "")).toHaveLength(200);
  });

  it("strips controls, DEL, C1 and bidi characters", () => {
    expect(programTitle("a\u0000b\u0007c\u061Cd\u202Ee\u007Ff\u0085g", "n")).toBe("abcdefg");
  });

  it("caps the title at 200 code points", () => {
    expect(programTitle("x".repeat(250), "n")).toBe("x".repeat(200));
  });

  it("A title of emoji is not split", () => {
    expect(programTitle("\u{1F600}".repeat(150), "n")).toBe("\u{1F600}".repeat(150));
    expect(programTitle("\u{1F600}".repeat(250), "n")).toBe("\u{1F600}".repeat(200));
  });
});
