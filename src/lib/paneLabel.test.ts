import { describe, expect, it } from "vitest";
import { paneLabel } from "./paneLabel";

describe("paneLabel", () => {
  it("shows the session name in the primary tone on the accent border", () => {
    expect(paneLabel({ text: "api", frameDrawn: true, accent: true })).toEqual({
      visible: true,
      text: "api",
      tone: "primary",
    });
  });

  it("is muted when the pane does not show the accent", () => {
    expect(paneLabel({ text: "web", frameDrawn: true, accent: false })).toEqual({
      visible: true,
      text: "web",
      tone: "muted",
    });
  });

  it("is hidden when the frame is not drawn", () => {
    expect(paneLabel({ text: "api", frameDrawn: false, accent: true }).visible).toBe(false);
  });

  it.each([
    ["null", null],
    ["empty", ""],
  ])("is hidden for %s text", (_id, text) => {
    expect(paneLabel({ text, frameDrawn: true, accent: true }).visible).toBe(false);
  });
});
