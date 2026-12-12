import type { Pane } from "./paneLayout";

export function paneLabelText(pane: Pane, sessionName: string | null): string | null {
  if (pane.shellId) return "Shell";
  return sessionName;
}

export function programTitle(_raw: string | null | undefined, _sessionName: string | null): string | null {
  return null;
}

export function paneLabelParts(
  _pane: Pane,
  _sessionName: string | null,
  _rawTitle: string | null | undefined,
): { name: string | null; title: string | null } {
  return { name: null, title: null };
}
