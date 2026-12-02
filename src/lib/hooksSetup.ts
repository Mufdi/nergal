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

export function hooksDialogTargets(
  _claude: HooksStatus | null,
  _codex: CodexHooksStatus | null,
): HooksTarget[] {
  return [];
}

export function canConfigureTargets(_targets: HooksTarget[], _results: TargetResults): boolean {
  return false;
}

export async function runHooksConfigure(
  _targets: HooksTarget[],
  prior: TargetResults,
  _invoke: (command: HooksCommand) => Promise<unknown>,
): Promise<{ results: TargetResults; done: boolean }> {
  return { results: prior, done: false };
}

export function setupSuccessDescription(_succeeded: HooksTargetId[]): string {
  return "";
}
