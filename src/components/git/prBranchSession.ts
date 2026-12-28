import { useSetAtom } from "jotai";
import { useOpenSession } from "@/components/layout/useSidebarController";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { invoke } from "@/lib/tauri";
import { isZenCovering } from "@/lib/zenCover";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import {
  activePrInChipMapAtom,
  gitChipModeAtom,
  prAnnotationsKey,
  prOpenBusyMapAtom,
  refreshGitInfoAtom,
  type GitInfo,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { rightPanelCollapsedMapAtom } from "@/stores/panelCollapse";
import { addAndActivateSessionAtom } from "@/stores/sessionActivation";
import { openPanel } from "@/stores/shortcuts";
import { toastsAtom } from "@/stores/toast";
import { activeSessionIdAtom, workspacesAtom, type Session, type Workspace } from "@/stores/workspace";
import { closeZenModeAtom, prZenAtom, zenModeAtom } from "@/stores/zenMode";

export function owningSession(
  workspaces: Workspace[],
  workspaceId: string,
  headRefName: string,
  gitInfoMap: Record<string, GitInfo>,
  activeSessionId: string | null,
): string | null {
  const ws = workspaces.find((w) => w.id === workspaceId);
  if (!ws) return null;
  const owners = ws.sessions.filter((s) => gitInfoMap[s.id]?.branch === headRefName);
  const owner =
    owners.find((s) => s.id === activeSessionId) ??
    [...owners].sort((a, b) => b.updated_at - a.updated_at)[0];
  return owner?.id ?? null;
}

interface LaunchFiles {
  branch: string;
  commit: string;
  files: string[];
}

type PrBranchOpen = { session: Session; created: boolean } | LaunchFiles;

const LAUNCH_FILES_SHOWN = 8;

function launchFilesBody({ branch, files }: LaunchFiles): string {
  const items = files.slice(0, LAUNCH_FILES_SHOWN).map((file) => `<li>${escapeHtml(file)}</li>`);
  if (files.length > LAUNCH_FILES_SHOWN) items.push(`<li>and ${files.length - LAUNCH_FILES_SHOWN} more</li>`);
  return [
    `<strong>${escapeHtml(branch)}</strong> changes files that can run commands on your computer:`,
    `<ul class="list-disc pl-4 break-all">${items.join("")}</ul>`,
    '<p class="mt-2">Open it only if you trust these changes.</p>',
  ].join("");
}

function confirmLaunchFiles(ask: LaunchFiles): Promise<boolean> {
  return confirm({
    title: "Open a session on this branch?",
    body: launchFilesBody(ask),
    confirmLabel: "Open session",
    kind: "warning",
    enterConfirms: false,
    confirmDelayMs: 700,
  });
}

export function usePrBranchOpen() {
  const refreshGitInfo = useSetAtom(refreshGitInfoAtom);
  const openExistingSession = useOpenSession();
  const addToast = useSetAtom(toastsAtom);

  function setOpening(prKey: string, value: boolean) {
    appStore.set(prOpenBusyMapAtom, (prev) => ({ ...prev, [prKey]: value }));
  }

  function showPullRequestIn(workspaceId: string, prNumber: number, session: Session, created: boolean) {
    // Closed first, so no session is ever switched behind a full view.
    if (isZenCovering(
      appStore.get(zenModeAtom),
      appStore.get(conflictsZenOpenAtom),
      appStore.get(prZenAtom),
    )) {
      appStore.set(conflictsZenOpenAtom, false);
      appStore.set(closeZenModeAtom);
    }
    appStore.set(activePrInChipMapAtom, (prev) => ({ ...prev, [workspaceId]: prNumber }));
    appStore.set(gitChipModeAtom, (prev) => ({ ...prev, [session.id]: "prs" }));
    appStore.set(rightPanelCollapsedMapAtom, (prev) => ({ ...prev, [session.id]: false }));
    if (created) {
      appStore.set(addAndActivateSessionAtom, session);
    } else {
      openExistingSession(session);
    }
    openPanel("git", { focus: false });
    void refreshGitInfo(session.id);
  }

  return async function openSessionOnBranch(workspaceId: string, prNumber: number) {
    const prKey = prAnnotationsKey(workspaceId, prNumber);
    if (appStore.get(prOpenBusyMapAtom)[prKey]) return;
    setOpening(prKey, true);
    try {
      const request = { workspaceId, prNumber, activeSessionId: appStore.get(activeSessionIdAtom) };
      let result = await invoke<PrBranchOpen>("open_pr_branch_session", request);
      // Asked again if the branch moves while the dialog is open.
      while ("files" in result) {
        if (!(await confirmLaunchFiles(result))) return;
        result = await invoke<PrBranchOpen>("open_pr_branch_session", {
          ...request,
          acceptedCommit: result.commit,
        });
      }
      const { session, created } = result;
      const listed = appStore.get(workspacesAtom).some((w) => w.sessions.some((s) => s.id === session.id));
      // The backend keeps the row of a deleted session until its undo window ends.
      if (!created && !listed) {
        throw `Session ${session.name} is on this branch and is being deleted. Try again in a few seconds.`;
      }
      showPullRequestIn(workspaceId, prNumber, session, created);
    } catch (err) {
      addToast({ message: "Could not open session", description: String(err), type: "error" });
    } finally {
      setOpening(prKey, false);
    }
  };
}
