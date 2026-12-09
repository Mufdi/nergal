import { describe, expect, it } from "vitest";
import { CLICKUP_LIST_NAME_CLASS, ROW_ACTIONS_CLASS } from "@/lib/panelRowClasses";

describe("panelRowClasses", () => {
  it("shows the row actions on hover", () => {
    const tokens = ROW_ACTIONS_CLASS.split(/\s+/);
    expect(tokens).toContain("hidden");
    expect(tokens).toContain("group-hover:flex");
  });

  it("does not reveal the row actions for the keyboard cursor", () => {
    expect(ROW_ACTIONS_CLASS).not.toContain("nav-selected");
  });

  it("keeps the ClickUp list name visible on the keyboard cursor", () => {
    expect(CLICKUP_LIST_NAME_CLASS).not.toContain("nav-selected");
  });

  it("still hides the ClickUp list name on hover", () => {
    expect(CLICKUP_LIST_NAME_CLASS.split(/\s+/)).toContain("group-hover:hidden");
  });
});
