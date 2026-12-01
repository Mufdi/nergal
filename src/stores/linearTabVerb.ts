export interface LinearTabVerbInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  inField: boolean;
  inLinearZone: boolean;
  inPanelZone: boolean;
  detailIssueId: string | null;
  selectedRowId: string | null;
}

/// The panel and the floating detail both carry data-focus-zone="linear", so
/// the panel zone decides which one the keypress belongs to: a row in the panel
/// must win over an open modal, otherwise T on a row would open the modal's issue.
export function resolveLinearTabVerb(
  input: LinearTabVerbInput,
): { id: string; fromModal: boolean } | null {
  const { code, mods, inField, inLinearZone, inPanelZone, detailIssueId, selectedRowId } = input;
  if (code !== "KeyT") return null;
  if (mods.ctrl || mods.alt || mods.meta || mods.shift) return null;
  if (inField || !inLinearZone) return null;
  const id = inPanelZone
    ? (selectedRowId ?? detailIssueId)
    : (detailIssueId ?? selectedRowId);
  if (!id) return null;
  return { id, fromModal: !inPanelZone };
}

/// The list keeps DOM focus on the panel wrapper (an ancestor of the linear
/// zone) and a selected row only exists while the list is the mounted tab, so
/// keys typed inside an issue tab resolve to null instead of reaching the list verbs.
export function linearVerbZone(input: {
  targetInLinear: boolean;
  targetInPanel: boolean;
  hasSelectedRow: boolean;
}): { inLinearZone: boolean; inPanelZone: boolean } | null {
  const { targetInLinear, targetInPanel, hasSelectedRow } = input;
  if (targetInLinear) return { inLinearZone: true, inPanelZone: targetInPanel };
  if (targetInPanel && hasSelectedRow) return { inLinearZone: true, inPanelZone: true };
  return null;
}
