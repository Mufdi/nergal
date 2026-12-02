export interface PaneGroupHandle {
  getLayout(): Record<string, number>;
  setLayout(layout: Record<string, number>): Record<string, number>;
}

export function applyEqualPaneLayout(group: PaneGroupHandle, paneIds: string[]): boolean {
  group.setLayout(Object.fromEntries(paneIds.map((id) => [id, 100 / paneIds.length])));
  return true;
}
