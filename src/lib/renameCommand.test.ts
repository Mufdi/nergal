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
});
