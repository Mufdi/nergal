import type { TabType } from "./rightPanel";

export type VaultIssueTarget = {
  workspaceId: string;
  projectDir: string;
  id: string;
};

export function vaultIssueTab(
  target: VaultIssueTarget,
  title: string,
): { id: string; type: Extract<TabType, "linear-vault-issue">; label: string; data: VaultIssueTarget } {
  const { workspaceId, projectDir, id } = target;
  return {
    id: `linear-vault-issue:${JSON.stringify([workspaceId, projectDir, id])}`,
    type: "linear-vault-issue",
    label: `${id} ${title}`.trim(),
    data: { workspaceId, projectDir, id },
  };
}
