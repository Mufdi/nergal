import { invoke } from "@/lib/tauri";
import { appStore } from "./jotaiStore";
import type { IssueView } from "./linear";
import { noteName } from "./obsidian";
import { toastsAtom } from "./toast";
import type { Session } from "./workspace";

export type PickedIssue = Pick<IssueView, "id" | "identifier" | "title">;

export interface SessionContextPicks {
  notes: string[];
  issue: PickedIssue | null;
}

export const NO_PICKS: SessionContextPicks = { notes: [], issue: null };

/// Uses the store-only commands: nothing may reach an agent before it launches with them.
export async function attachSessionContext(
  session: Session,
  picks: SessionContextPicks,
): Promise<Session> {
  let pinned = session.pinned_note_paths;
  let issueId = session.active_linear_issue_id;
  const failures: string[] = [];
  for (const path of picks.notes) {
    try {
      pinned = await invoke<string[]>("pin_vault_note", { sessionId: session.id, path });
    } catch (err) {
      failures.push(`Note "${noteName(path)}": ${String(err)}`);
    }
  }
  const issue = picks.issue;
  if (issue) {
    try {
      await invoke("linear_bind_issue", { sessionId: session.id, issueId: issue.id });
      issueId = issue.id;
    } catch (err) {
      failures.push(`Issue ${issue.identifier ?? issue.title}: ${String(err)}`);
    }
  }
  if (failures.length > 0) {
    appStore.set(toastsAtom, {
      id: "session-context",
      message: "Session created without some context",
      description: failures.join(" · "),
      type: "error",
    });
  }
  return { ...session, pinned_note_paths: pinned, active_linear_issue_id: issueId };
}
