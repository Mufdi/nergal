import type { Pane } from "./paneLayout";

export function paneLabelText(pane: Pane, sessionName: string | null): string | null {
  if (pane.shellId) return "Shell";
  return sessionName;
}
