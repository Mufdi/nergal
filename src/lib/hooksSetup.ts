import type { CodexHooksStatus, HooksStatus } from "@/lib/types";

export function shouldOpenHooksDialog(status: HooksStatus | null): boolean {
  return status !== null && !status.registered;
}

export function canConfigure(status: HooksStatus): boolean {
  return status.binary_on_path;
}

export type HooksTargetId = "claude" | "codex";
export type HooksCommand = "setup_hooks" | "setup_codex_hooks";

export interface HooksTarget {
  id: HooksTargetId;
  title: string;
  path: string;
  backupName: string;
  command: HooksCommand;
  runnable: boolean;
  error: string | null;
}

export type TargetResult = { status: "idle" } | { status: "ok" } | { status: "error"; message: string };
export type TargetResults = Record<HooksTargetId, TargetResult>;

const TARGET_ORDER: HooksTargetId[] = ["claude", "codex"];

export function hooksDialogTargets(
  claude: HooksStatus | null,
  codex: CodexHooksStatus | null,
): HooksTarget[] {
  const targets: HooksTarget[] = [];
  if (claude && !claude.registered) {
    targets.push({
      id: "claude",
      title: "Claude Code",
      path: claude.settings_path,
      backupName: "settings.json.bak",
      command: "setup_hooks",
      runnable: canConfigure(claude),
      error: null,
    });
  }
  if (codex && codex.codex_installed && (!codex.registered || codex.error !== null)) {
    targets.push({
      id: "codex",
      title: "Codex",
      path: codex.hooks_path,
      backupName: "hooks.json.bak",
      command: "setup_codex_hooks",
      runnable: codex.binary_on_path && codex.error === null,
      error: codex.error,
    });
  }
  return targets;
}

export function canConfigureTargets(targets: HooksTarget[], results: TargetResults): boolean {
  return targets.some((t) => t.runnable && results[t.id].status !== "ok");
}

export async function runHooksConfigure(
  targets: HooksTarget[],
  prior: TargetResults,
  invoke: (command: HooksCommand) => Promise<unknown>,
): Promise<{ results: TargetResults; done: boolean }> {
  const results: TargetResults = { ...prior };
  for (const id of TARGET_ORDER) {
    const target = targets.find((t) => t.id === id);
    if (!target || !target.runnable || results[id].status === "ok") continue;
    try {
      await invoke(target.command);
      results[id] = { status: "ok" };
    } catch (err) {
      results[id] = { status: "error", message: err instanceof Error ? err.message : String(err) };
    }
  }
  const invoked = targets.filter((t) => t.runnable);
  const done = invoked.length > 0 && invoked.every((t) => results[t.id].status === "ok");
  return { results, done };
}

export function hooksDialogDescription(targets: HooksTarget[]): string {
  const ids = targets.map((t) => t.id);
  if (ids.includes("claude")) {
    return "Activities, Tasks, plan review and questions need Nergal's hooks. Some are missing or out of date.";
  }
  return "Activities and Tasks for Codex sessions need Nergal's hooks. They are missing or out of date.";
}

export function succeededTargets(results: TargetResults): HooksTargetId[] {
  return TARGET_ORDER.filter((id) => results[id].status === "ok");
}

export function setupSuccessDescription(succeeded: HooksTargetId[]): string {
  if (succeeded.includes("codex")) {
    return "New sessions will report to Nergal. In Codex, approve the new hooks with /hooks.";
  }
  return "New Claude Code sessions will report to Nergal.";
}
