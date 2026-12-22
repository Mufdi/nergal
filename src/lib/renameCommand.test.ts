import { describe, expect, it } from "vitest";
import { renameCommandFor } from "./renameCommand";

describe("renameCommandFor", () => {
  it.each([
    ["claude-code", "/rename"],
    ["pi", "/name"],
    ["codex", null],
    ["opencode", null],
  ])("%s maps to %s", (agentId, expected) => {
    expect(renameCommandFor(agentId)).toBe(expected);
  });

  it("Claude Code manual rename is unchanged", () => {
    expect(renameCommandFor("claude-code")).toBe("/rename");
  });

  it("the frontend writes nothing for a Codex rename because the backend pastes and submits it", () => {
    expect(renameCommandFor("codex")).toBeNull();
  });
});
