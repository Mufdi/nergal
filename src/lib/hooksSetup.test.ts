import { describe, it, expect } from "vitest";
import {
  shouldOpenHooksDialog,
  canConfigure,
  hooksDialogTargets,
  canConfigureTargets,
  runHooksConfigure,
  setupSuccessDescription,
  type HooksCommand,
  type TargetResults,
} from "@/lib/hooksSetup";
import type { CodexHooksStatus, HooksStatus } from "@/lib/types";

function status(overrides: Partial<HooksStatus>): HooksStatus {
  return {
    registered: false,
    settings_path: "/home/u/.claude/settings.json",
    binary_on_path: true,
    ...overrides,
  };
}

describe("shouldOpenHooksDialog", () => {
  it("is false when hooks are already registered", () => {
    expect(shouldOpenHooksDialog(status({ registered: true }))).toBe(false);
  });

  it("is true when hooks are not registered", () => {
    expect(shouldOpenHooksDialog(status({ registered: false }))).toBe(true);
  });

  it("is false while the status has not loaded", () => {
    expect(shouldOpenHooksDialog(null)).toBe(false);
  });
});

describe("canConfigure", () => {
  it("is true when the binary is on PATH", () => {
    expect(canConfigure(status({ binary_on_path: true }))).toBe(true);
  });

  it("is false when the binary is not on PATH", () => {
    expect(canConfigure(status({ binary_on_path: false }))).toBe(false);
  });
});

function codexStatus(overrides: Partial<CodexHooksStatus>): CodexHooksStatus {
  return {
    registered: false,
    hooks_path: "/home/u/.codex/hooks.json",
    binary_on_path: true,
    codex_installed: true,
    error: null,
    ...overrides,
  };
}

const registeredClaude = status({ registered: true });
const idle: TargetResults = { claude: { status: "idle" }, codex: { status: "idle" } };

function ids(claude: HooksStatus | null, codex: CodexHooksStatus | null) {
  return hooksDialogTargets(claude, codex).map((t) => t.id);
}

describe("hooksDialogTargets", () => {
  it("opens for Claude Code alone, with its path, title and backup name", () => {
    const [target] = hooksDialogTargets(status({}), codexStatus({ registered: true }));
    expect(target).toMatchObject({
      id: "claude",
      title: "Claude Code",
      path: "/home/u/.claude/settings.json",
      backupName: "settings.json.bak",
      command: "setup_hooks",
      runnable: true,
    });
  });

  it("opens for Codex alone, with the hooks file and hooks.json.bak", () => {
    const targets = hooksDialogTargets(registeredClaude, codexStatus({}));
    expect(targets).toHaveLength(1);
    expect(targets[0]).toMatchObject({
      id: "codex",
      title: "Codex",
      path: "/home/u/.codex/hooks.json",
      backupName: "hooks.json.bak",
      command: "setup_codex_hooks",
      runnable: true,
      error: null,
    });
  });

  it("orders Claude Code before Codex", () => {
    expect(ids(status({}), codexStatus({}))).toEqual(["claude", "codex"]);
  });

  it.each([
    ["both registered", registeredClaude, codexStatus({ registered: true })],
    ["Codex not installed", registeredClaude, codexStatus({ codex_installed: false })],
    [
      "Codex not installed with an error",
      registeredClaude,
      codexStatus({ codex_installed: false, error: "invalid JSON in hooks.json" }),
    ],
    ["both probes rejected", null, null],
  ])("lists no target when %s", (_name, claude, codex) => {
    expect(ids(claude, codex)).toEqual([]);
  });

  it("ignores a rejected Codex probe and keeps Claude Code", () => {
    expect(ids(status({}), null)).toEqual(["claude"]);
  });

  it("shows the Codex probe error and marks the target not runnable", () => {
    const [target] = hooksDialogTargets(
      registeredClaude,
      codexStatus({ error: "invalid JSON in hooks.json" }),
    );
    expect(target).toMatchObject({
      id: "codex",
      error: "invalid JSON in hooks.json",
      runnable: false,
    });
  });

  it("marks a target not runnable when nergal is not on PATH", () => {
    const [target] = hooksDialogTargets(registeredClaude, codexStatus({ binary_on_path: false }));
    expect(target.runnable).toBe(false);
  });
});

describe("canConfigureTargets", () => {
  it("is false when the only target has an error", () => {
    const targets = hooksDialogTargets(registeredClaude, codexStatus({ error: "boom" }));
    expect(canConfigureTargets(targets, idle)).toBe(false);
  });

  it("is false when the only target lacks the binary on PATH", () => {
    const targets = hooksDialogTargets(registeredClaude, codexStatus({ binary_on_path: false }));
    expect(canConfigureTargets(targets, idle)).toBe(false);
  });

  it("is true when at least one target is runnable", () => {
    const targets = hooksDialogTargets(status({}), codexStatus({ error: "boom" }));
    expect(canConfigureTargets(targets, idle)).toBe(true);
  });
});

describe("runHooksConfigure", () => {
  const both = () => hooksDialogTargets(status({}), codexStatus({}));

  function recorder(failures: Partial<Record<HooksCommand, string>> = {}) {
    const calls: HooksCommand[] = [];
    const invoke = async (command: HooksCommand) => {
      calls.push(command);
      const failure = failures[command];
      if (failure !== undefined) throw new Error(failure);
    };
    return { calls, invoke };
  }

  it("runs Claude Code then Codex once each and is done", async () => {
    const { calls, invoke } = recorder();
    const { results, done } = await runHooksConfigure(both(), idle, invoke);
    expect(calls).toEqual(["setup_hooks", "setup_codex_hooks"]);
    expect(results).toEqual({ claude: { status: "ok" }, codex: { status: "ok" } });
    expect(done).toBe(true);
  });

  it("keeps the dialog open when Codex fails, shows the message and spares Claude Code on retry", async () => {
    const first = recorder({ setup_codex_hooks: "boom" });
    const { results, done } = await runHooksConfigure(both(), idle, first.invoke);
    expect(done).toBe(false);
    expect(results.claude).toEqual({ status: "ok" });
    expect(results.codex).toEqual({ status: "error", message: "boom" });

    const retry = recorder();
    const second = await runHooksConfigure(both(), results, retry.invoke);
    expect(retry.calls).toEqual(["setup_codex_hooks"]);
    expect(second.done).toBe(true);
  });

  it("still runs Codex after Claude Code fails", async () => {
    const { calls, invoke } = recorder({ setup_hooks: "nope" });
    const { results, done } = await runHooksConfigure(both(), idle, invoke);
    expect(calls).toEqual(["setup_hooks", "setup_codex_hooks"]);
    expect(results.claude).toEqual({ status: "error", message: "nope" });
    expect(results.codex).toEqual({ status: "ok" });
    expect(done).toBe(false);
  });

  it("never invokes a target that is not runnable", async () => {
    const targets = hooksDialogTargets(status({}), codexStatus({ error: "bad file" }));
    const { calls, invoke } = recorder();
    await runHooksConfigure(targets, idle, invoke);
    expect(calls).toEqual(["setup_hooks"]);
  });
});

describe("setupSuccessDescription", () => {
  it("points to /hooks after Codex setup", () => {
    expect(setupSuccessDescription(["codex"])).toContain("/hooks");
    expect(setupSuccessDescription(["claude", "codex"])).toContain("/hooks");
  });

  it("does not mention /hooks for Claude Code alone", () => {
    expect(setupSuccessDescription(["claude"])).not.toContain("/hooks");
  });
});
