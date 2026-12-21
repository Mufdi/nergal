import { describe, expect, it } from "vitest";
import { activityRowText, type AgentActivityEntry } from "./agentActivity";

function entry(args_summary: string): AgentActivityEntry {
  return {
    id: 1,
    ts_ms: new Date(2026, 11, 19, 14, 5, 9).getTime(),
    transport: "socket",
    caller_kind: "session",
    caller_session_id: null,
    caller_label: "api-fix",
    command: "theme.set",
    args_summary,
    destructive: false,
    confirmation: "none",
    outcome: "ok",
    error_reason: null,
    duration_ms: 3,
  };
}

describe("Enter copies the selected activity row", () => {
  it("leaves out an empty args object", () => {
    expect(activityRowText(entry("{}"))).toBe("2026-12-19 14:05:09 · api-fix · theme.set · ok");
  });

  it("leaves out an empty args array", () => {
    expect(activityRowText(entry("[]"))).toBe("2026-12-19 14:05:09 · api-fix · theme.set · ok");
  });

  it("keeps args that are present", () => {
    expect(activityRowText(entry('{"id":"v1-light"}'))).toBe(
      '2026-12-19 14:05:09 · api-fix · theme.set · {"id":"v1-light"} · ok',
    );
  });
});
