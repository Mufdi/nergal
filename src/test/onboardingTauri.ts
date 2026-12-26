import { vi } from "vitest";

/// Stand-in for `@/lib/tauri` and the `@tauri-apps/api` modules the Getting started tests reach.

type Response = unknown | ((args: Record<string, unknown>) => unknown);

export interface Backend {
  calls: { command: string; args: Record<string, unknown> }[];
  responses: Record<string, Response>;
}

// On globalThis so the records survive `vi.resetModules()`.
const holder = globalThis as typeof globalThis & { __onboardingBackend?: Backend };
export const backend: Backend = (holder.__onboardingBackend ??= { calls: [], responses: {} });

const DEFAULT_RESPONSES: Record<string, Response> = {
  detect_editors: [],
  list_available_agents: [],
  check_system_health: { missingBinaries: [] },
  get_git_status: { staged: [], unstaged: [], untracked: [] },
  get_pr_preview_data: { commits: [], staged_count: 0 },
  scratchpad_list_tabs: [{ tab_id: "tab-1", position: 0, created_at: 0, updated_at: 0 }],
  scratchpad_read_tab: "",
  scratchpad_get_path: "/h/scratch",
  linear_sync_status: { state: "no_key", selectedTeamIds: [] },
  linear_list_workspaces: [],
  install_guide_skill: {
    claude: "/h/.claude/skills/nergal-guide/SKILL.md",
    codex: "/h/.agents/skills/nergal-guide/SKILL.md",
  },
};

export function resetBackend(): void {
  backend.calls.length = 0;
  backend.responses = { ...DEFAULT_RESPONSES };
}

export async function invoke(command: string, args: Record<string, unknown> = {}): Promise<unknown> {
  backend.calls.push({ command, args });
  const response = backend.responses[command];
  return typeof response === "function" ? response(args) : response;
}

export const listen = vi.fn(async () => () => {});
export const emit = vi.fn(async () => {});
export const subscribe = () => () => {};
export const generateId = (prefix = "id") => `${prefix}-test`;
export const getVersion = async () => "0.0.0";

export const getCurrentWindow = () => ({
  isMaximized: async () => false,
  isFocused: async () => true,
  onResized: async () => () => {},
  onFocusChanged: async () => () => {},
  setFullscreen: async () => {},
  minimize: async () => {},
  toggleMaximize: async () => {},
  close: async () => {},
});
