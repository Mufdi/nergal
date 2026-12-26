import { atom } from "jotai";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { invoke } from "@/lib/tauri";
import { appStore } from "./jotaiStore";
import { workspacesAtom, type Workspace } from "./workspace";

const CHECK_LIMIT_MS = 10_000;
/// The dialog can show seconds after the request, under a click or a key already on its way.
const CONFIRM_LOCK_MS = 700;

type LossReason = "uncommitted" | "detached_commits" | "submodule" | "unreadable";

interface DeletePreview {
  at_risk: { session_id: string; session_name: string; folder: string; reason: LossReason }[];
  branches: string[];
}

const LOSS_TITLES: Record<LossReason, string> = {
  uncommitted: "Uncommitted changes will be lost",
  detached_commits: "Commits on no branch will be lost",
  submodule: "Work in submodules will be lost",
  unreadable: "Unchecked worktrees will be lost",
};

/// Workspaces between the request to delete them and the answer to the dialog.
export const workspaceDeleteRequestsAtom = atom<ReadonlyMap<string, "checking" | "asking">>(new Map());

function setPhase(workspaceId: string, phase: "checking" | "asking" | null): void {
  appStore.set(workspaceDeleteRequestsAtom, (prev) => {
    const next = new Map(prev);
    if (phase) next.set(workspaceId, phase);
    else next.delete(workspaceId);
    return next;
  });
}

/// `null` when the check fails or is late: the workspace stays deletable, with no loss accepted.
async function checkWorktrees(workspaceId: string): Promise<DeletePreview | null> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<null>((resolve) => {
    timer = setTimeout(() => resolve(null), CHECK_LIMIT_MS);
  });
  try {
    const preview = await Promise.race([
      invoke<DeletePreview>("workspace_delete_preview", { workspaceId }),
      late,
    ]);
    return preview && Array.isArray(preview.at_risk) ? preview : null;
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

function section(title: string, entries: string[]): string {
  if (entries.length === 0) return "";
  const items = entries.map((entry) => `<li>${escapeHtml(entry)}</li>`).join("");
  return `<p class="mt-2 font-medium">${escapeHtml(title)}</p><ul class="list-disc pl-4">${items}</ul>`;
}

function dialogBody(workspace: Workspace, preview: DeletePreview | null): string {
  const count = workspace.sessions.length;
  const parts = [`<strong>${escapeHtml(workspace.name)}</strong> will be removed from the sidebar.`];
  if (count > 0) {
    // Without a check some may stay, so nothing is promised about the worktrees.
    const worktrees = preview ? " and their worktrees" : "";
    const sessions = escapeHtml(`${count} session${count === 1 ? "" : "s"}${worktrees} will be removed.`);
    parts.push(`<br /><span class="text-muted-foreground text-[11px]">${sessions}</span>`);
  }
  if (!preview) {
    parts.push('<p class="mt-2">Nergal could not check the worktrees. It will keep the ones with uncommitted work.</p>');
    return parts.join("");
  }
  for (const [reason, title] of Object.entries(LOSS_TITLES)) {
    const entries = preview.at_risk
      .filter((worktree) => worktree.reason === reason)
      .map((worktree) => `${worktree.session_name} (${worktree.folder})`);
    parts.push(section(title, entries));
  }
  parts.push(section("Branches that will be deleted", preview.branches));
  return parts.join("");
}

const listed = (workspaceId: string) => appStore.get(workspacesAtom).find((w) => w.id === workspaceId);

/// Resolves to `null` unless the user confirms. Asking again before the answer does nothing.
export async function confirmWorkspaceDelete(
  workspaceId: string,
): Promise<{ workspace: Workspace; acceptedLossSessionIds: string[] } | null> {
  if (appStore.get(workspaceDeleteRequestsAtom).has(workspaceId)) return null;
  setPhase(workspaceId, "checking");
  try {
    const preview = await checkWorktrees(workspaceId);
    const asked = listed(workspaceId);
    if (!asked) return null;
    setPhase(workspaceId, "asking");
    const ok = await confirm({
      title: "Remove workspace?",
      body: dialogBody(asked, preview),
      confirmLabel: "Remove",
      cancelLabel: "Cancel",
      kind: "warning",
      destructive: true,
      confirmDelayMs: CONFIRM_LOCK_MS,
      enterConfirms: preview !== null && preview.at_risk.length === 0,
    });
    const workspace = listed(workspaceId);
    if (!ok || !workspace) return null;
    const acceptedLossSessionIds = [...new Set(preview?.at_risk.map((w) => w.session_id))];
    return { workspace, acceptedLossSessionIds };
  } finally {
    setPhase(workspaceId, null);
  }
}
