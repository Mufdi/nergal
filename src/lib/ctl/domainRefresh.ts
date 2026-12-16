export type RefreshDomain = "git" | "tasks" | "annotations" | "plans" | "branches" | "linear" | "scratchpad" | "vault-pins";

export interface DomainChangedEvent {
  domain: string;
  session_id?: string;
  workspace_id?: string;
  cleared?: boolean;
  spec_key?: string;
  deleted_id?: string;
}

export type RefreshAction =
  | { kind: "git"; sessionId: string }
  | { kind: "tasks"; sessionId: string }
  | {
      kind: "annotations";
      scope: "plan" | "spec";
      sessionId: string;
      cleared: boolean;
      specKey?: string;
      deletedId?: string;
    }
  | { kind: "plans"; sessionId: string }
  | { kind: "branches"; workspaceId: string }
  | { kind: "linear" }
  | { kind: "scratchpad" }
  | { kind: "vault-pins"; sessionId?: string };

export function refreshPlan(event: DomainChangedEvent): RefreshAction[] {
  const { session_id: sessionId, workspace_id: workspaceId } = event;
  switch (event.domain) {
    case "git":
    case "tasks":
    case "plans":
      return sessionId ? [{ kind: event.domain, sessionId }] : [];
    case "annotations": {
      const cleared = event.cleared === true;
      const deletedId = event.deleted_id;
      if (event.spec_key) {
        return [
          {
            kind: "annotations",
            scope: "spec",
            sessionId: sessionId ?? "",
            cleared,
            specKey: event.spec_key,
            deletedId,
          },
        ];
      }
      if (!sessionId) return [];
      return [
        { kind: "annotations", scope: "plan", sessionId, cleared, deletedId },
        { kind: "annotations", scope: "spec", sessionId, cleared },
      ];
    }
    case "branches":
      return workspaceId ? [{ kind: "branches", workspaceId }] : [];
    case "linear":
      return [{ kind: "linear" }];
    case "scratchpad":
      return [{ kind: "scratchpad" }];
    case "vault-pins":
      return [sessionId ? { kind: "vault-pins", sessionId } : { kind: "vault-pins" }];
    default:
      return [];
  }
}
