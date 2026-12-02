import { describe, expect, it } from "vitest";
import { paneLabelText } from "./paneLabelText";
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
