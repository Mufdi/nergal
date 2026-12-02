import { describe, it, expect } from "vitest";
import {
  hooksDialogDescription,
  hooksDialogTargets,
  runHooksConfigure,
  setupSuccessDescription,
  succeededTargets,
  type HooksCommand,
  type TargetResults,
} from "@/lib/hooksSetup";
import type { CodexHooksStatus, HooksStatus } from "@/lib/types";

const idle: TargetResults = { claude: { status: "idle" }, codex: { status: "idle" } };

const claude: HooksStatus = {
  registered: false,
  settings_path: "settings.json",
  binary_on_path: true,
} as HooksStatus;

const brokenCodex: CodexHooksStatus = {
  registered: false,
  hooks_path: "hooks.json",
  binary_on_path: true,
  codex_installed: true,
  error: "malformed hooks.json",
} as CodexHooksStatus;

const okCodex: CodexHooksStatus = { ...brokenCodex, error: null } as CodexHooksStatus;

const noop = async (_: HooksCommand) => {};

describe("runHooksConfigure done", () => {
  it("closes when every invoked target succeeded even if another target has a probe error", async () => {
    const targets = hooksDialogTargets(claude, brokenCodex);
    const { done, results } = await runHooksConfigure(targets, idle, noop);
    expect(results.claude).toEqual({ status: "ok" });
    expect(results.codex).toEqual({ status: "idle" });
    expect(done).toBe(true);
  });

  it("is not done when nothing is runnable", async () => {
    const targets = hooksDialogTargets(null, brokenCodex);
    const { done } = await runHooksConfigure(targets, idle, noop);
    expect(done).toBe(false);
  });
});

describe("per-target copy", () => {
  it("does not promise plan review or questions for a Codex-only dialog", () => {
    const text = hooksDialogDescription(hooksDialogTargets(null, okCodex));
    expect(text).not.toMatch(/plan review|questions/i);
  });

  it("keeps the Claude Code wording when Claude Code is a target", () => {
    expect(hooksDialogDescription(hooksDialogTargets(claude, okCodex))).toMatch(/plan review/);
  });

  it("keeps the /hooks hint when Codex succeeded in a partial run", () => {
    const succeeded = succeededTargets({ claude: { status: "error", message: "x" }, codex: { status: "ok" } });
    expect(succeeded).toEqual(["codex"]);
    expect(setupSuccessDescription(succeeded)).toContain("/hooks");
  });
});
