import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { activityRowText, activitySelectionStep, type AgentActivityEntry } from "./agentActivity";
import { shortcutRegistryAtom } from "./shortcuts";
import { appStore } from "./jotaiStore";
import { visiblePanelButtonTypes } from "@/components/layout/topBarPanels";

function entry(over: Partial<AgentActivityEntry>): AgentActivityEntry {
  return {
    id: 1,
    ts_ms: new Date(2026, 11, 19, 14, 5, 9).getTime(),
    transport: "socket",
    caller_kind: "agent",
    caller_session_id: null,
    caller_label: "api-fix",
    command: "theme.set",
    args_summary: "id=v1-light",
    destructive: false,
    confirmation: "none",
    outcome: "ok",
    error_reason: null,
    duration_ms: 3,
    ...over,
  };
}

describe("Enter copies the selected activity row", () => {
  it("joins local time, caller, command, args and result", () => {
    expect(activityRowText(entry({}))).toBe("2026-12-19 14:05:09 · api-fix · theme.set · id=v1-light · ok");
  });
  it("leaves empty args out and shows outcome with reason", () => {
    expect(
      activityRowText(entry({ args_summary: "", outcome: "refused", error_reason: "agent_control_disabled" })),
    ).toBe("2026-12-19 14:05:09 · api-fix · theme.set · refused: agent_control_disabled");
  });
  it("shows the bare outcome when there is no reason", () => {
    expect(activityRowText(entry({ outcome: "cancelled" }))).toBe(
      "2026-12-19 14:05:09 · api-fix · theme.set · id=v1-light · cancelled",
    );
  });
});

describe("Page keys move the selection ten rows", () => {
  it("PageDown moves ten and clamps to the last row", () => {
    expect(activitySelectionStep("PageDown", 3, 25)).toBe(13);
    expect(activitySelectionStep("PageDown", 13, 25)).toBe(23);
    expect(activitySelectionStep("PageDown", 23, 25)).toBe(24);
  });
  it("PageUp moves ten and clamps to the first row", () => {
    expect(activitySelectionStep("PageUp", 15, 25)).toBe(5);
    expect(activitySelectionStep("PageUp", 5, 25)).toBe(0);
  });
  it("arrows move one row, clamped", () => {
    expect(activitySelectionStep("ArrowDown", 24, 25)).toBe(24);
    expect(activitySelectionStep("ArrowUp", 0, 25)).toBe(0);
    expect(activitySelectionStep("ArrowDown", 2, 25)).toBe(3);
  });
  it("other keys keep the index", () => {
    expect(activitySelectionStep("Home", 7, 25)).toBe(7);
  });
});

describe("Leader Shift+A opens Agent activity", () => {
  it("binds open-agent-activity to leader shift+a", () => {
    const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === "open-agent-activity");
    expect(action?.keys).toBe("leader shift+a");
  });
  it("the top bar lists agentactivity last when agent control is on", () => {
    const flags = {
      planAvailable: true,
      obsidianEnabled: true,
      clickupConfigured: true,
      linearConfigured: true,
      crossSessionEnabled: true,
      agentControlEnabled: true,
    };
    const types = visiblePanelButtonTypes(flags);
    expect(types.slice(-2)).toEqual(["crosssession", "agentactivity"]);
  });
  it("the top bar hides agentactivity when agent control is off", () => {
    const types = visiblePanelButtonTypes({
      planAvailable: true,
      obsidianEnabled: true,
      clickupConfigured: true,
      linearConfigured: true,
      crossSessionEnabled: true,
      agentControlEnabled: false,
    });
    expect(types).not.toContain("agentactivity");
  });
});
