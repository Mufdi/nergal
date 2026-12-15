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

export function refreshPlan(event: DomainChangedEvent): RefreshAction[] {
  const { session_id: sessionId, workspace_id: workspaceId } = event;
  switch (event.domain) {
    case "git":
    case "tasks":
    case "plans":
      return sessionId ? [{ kind: event.domain, sessionId }] : [];
    case "annotations": {
      if (!sessionId) return [];
      const cleared = event.cleared === true;
      return [
        { kind: "annotations", scope: "plan", sessionId, cleared },
        { kind: "annotations", scope: "spec", sessionId, cleared },
      ];
    }
    case "branches":
      return workspaceId ? [{ kind: "branches", workspaceId }] : [];
    default:
      return [];
  }
}
