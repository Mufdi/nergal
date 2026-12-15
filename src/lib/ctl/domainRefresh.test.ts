import { describe, expect, it } from "vitest";
import { refreshPlan } from "@/lib/ctl/domainRefresh";

describe("refreshPlan", () => {
  it("Git panel follows a ctl commit", () => {
    expect(refreshPlan({ domain: "git", session_id: "S1" })).toEqual([{ kind: "git", sessionId: "S1" }]);
  });

  it("maps tasks to the task refresh of the session", () => {
    expect(refreshPlan({ domain: "tasks", session_id: "S1" })).toEqual([{ kind: "tasks", sessionId: "S1" }]);
  });

  it("maps annotations to a plan and a spec refresh", () => {
    const actions = refreshPlan({ domain: "annotations", session_id: "S1" });
    expect(actions).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ kind: "annotations", scope: "plan", sessionId: "S1" }),
        expect.objectContaining({ kind: "annotations", scope: "spec", sessionId: "S1" }),
      ]),
    );
  });

  it("carries cleared into the annotation actions", () => {
    const actions = refreshPlan({ domain: "annotations", session_id: "S1", cleared: true });
    expect(actions.length).toBeGreaterThan(0);
    for (const action of actions) expect(action).toMatchObject({ kind: "annotations", cleared: true });
  });

  it("maps plans to the plan reload of the session", () => {
    expect(refreshPlan({ domain: "plans", session_id: "S1" })).toEqual([{ kind: "plans", sessionId: "S1" }]);
  });

  it("maps branches to the branch reload of the workspace", () => {
    expect(refreshPlan({ domain: "branches", workspace_id: "W1" })).toEqual([{ kind: "branches", workspaceId: "W1" }]);
  });

  it("returns no action for an unknown domain", () => {
    expect(refreshPlan({ domain: "weather", session_id: "S1" })).toEqual([]);
  });

  it.each(["git", "tasks", "annotations", "plans"])(
    "returns no action for %s without a session id",
    (domain) => {
      expect(refreshPlan({ domain })).toEqual([]);
    },
  );

  it("returns no action for branches without a workspace id", () => {
    expect(refreshPlan({ domain: "branches", session_id: "S1" })).toEqual([]);
  });
});
