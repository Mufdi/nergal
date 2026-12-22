const mounted = new Map<string, number>();

export function registerMountedEditor(tabId: string): () => void {
  mounted.set(tabId, (mounted.get(tabId) ?? 0) + 1);
  let released = false;
  return () => {
    if (released) return;
    released = true;
    const left = (mounted.get(tabId) ?? 1) - 1;
    if (left <= 0) mounted.delete(tabId);
    else mounted.set(tabId, left);
  };
}

export function mountedEditorIds(): string[] {
  return [...mounted.keys()];
}
