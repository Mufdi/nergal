import { describe, expect, it } from "vitest";
import { agentAccessFailureNotice } from "./agentAccessFailure";

describe("agentAccessFailureNotice", () => {
  it("names the toggle and carries the reason of an Error", () => {
    expect(agentAccessFailureNotice("toggle", new Error("window is busy"))).toEqual({
      title: "Agent access was not changed",
      description: "window is busy",
    });
  });

  it("names the stop and carries a string reason", () => {
    expect(agentAccessFailureNotice("stop", "no session")).toEqual({
      title: "The agent could not be stopped",
      description: "no session",
    });
  });

  it("falls back to a retry hint when there is no usable reason", () => {
    for (const error of [undefined, null, {}, "", new Error("")]) {
      expect(agentAccessFailureNotice("toggle", error).description).toBe("Try again.");
    }
  });

  it("bounds a long reason", () => {
    const notice = agentAccessFailureNotice("toggle", "x".repeat(500));
    expect(notice.description.length).toBeLessThanOrEqual(160);
  });
});
