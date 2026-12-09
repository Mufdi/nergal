import type { Tab } from "@/stores/rightPanel";

export interface ResolvedPath {
  path: string;
  rel: string;
  alias: string;
  line: number | null;
}

export function findFileTab(_tabs: Tab[], _sessionId: string, _resolved: ResolvedPath): Tab | undefined {
  return undefined;
}

export function openFileTab(_params: { resolved: ResolvedPath; sessionId: string; line: number | null }): void {}
