export type RefreshDomain = "git" | "tasks" | "annotations" | "plans" | "branches";

export interface DomainChangedEvent {
  domain: string;
  session_id?: string;
  workspace_id?: string;
  cleared?: boolean;
}

export type RefreshAction =
  | { kind: "git"; sessionId: string }
  | { kind: "tasks"; sessionId: string }
  | { kind: "annotations"; scope: "plan" | "spec"; sessionId: string; cleared: boolean }
  | { kind: "plans"; sessionId: string }
  | { kind: "branches"; workspaceId: string };

export function refreshPlan(_event: DomainChangedEvent): RefreshAction[] {
  return [];
}
