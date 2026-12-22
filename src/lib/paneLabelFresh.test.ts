import { describe, expect, it } from "vitest";
import { paneLabelParts } from "./paneLabelText";
import type { Pane } from "./paneLayout";

const sessionPane: Pane = { id: "pane-0", sessionId: "s1", size: 50 };

describe("label of a session whose program never set a title", () => {
  it("shows only the name when the snapshot reports no title", () => {
    expect(paneLabelParts(sessionPane, "api", null)).toEqual({ name: "api", title: null });
    expect(paneLabelParts(sessionPane, "api", undefined)).toEqual({ name: "api", title: null });
  });

  it("shows a title the program set", () => {
    expect(paneLabelParts(sessionPane, "api", "codex")).toEqual({ name: "api", title: "codex" });
  });
});
