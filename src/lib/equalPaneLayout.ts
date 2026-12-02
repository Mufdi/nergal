export interface PaneGroupHandle {
  getLayout(): Record<string, number>;
  setLayout(layout: Record<string, number>): Record<string, number>;
}

// react-resizable-panels registers a new panel set in a later layout effect, and
// setLayout throws when its keys differ from the registered ones.
export function applyEqualPaneLayout(group: PaneGroupHandle, paneIds: string[]): boolean {
  if (paneIds.length === 0) return false;
  try {
    const registered = Object.keys(group.getLayout());
    if (registered.length !== paneIds.length || !paneIds.every((id) => registered.includes(id))) return false;
    group.setLayout(Object.fromEntries(paneIds.map((id) => [id, 100 / paneIds.length])));
    return true;
  } catch {
    return false;
  }
}
