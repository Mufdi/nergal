export interface LinearTabVerbInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  inField: boolean;
  inLinearZone: boolean;
  inPanelZone: boolean;
  detailIssueId: string | null;
  selectedRowId: string | null;
}

export function resolveLinearTabVerb(
  _input: LinearTabVerbInput,
): { id: string; fromModal: boolean } | null {
  return null;
}
