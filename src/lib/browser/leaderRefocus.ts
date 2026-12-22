let originTab: string | null = null;

export function noteLeaderStartedFromPage(tabId: string | null): void {
  originTab = tabId;
}

export function clearLeaderOrigin(): void {
  originTab = null;
}

/// Esc, a second leader press or the timeout end a page-started leader without moving focus
/// anywhere, so the page that held it must get it back.
export function refocusAfterLeaderAbort(focus: (tabId: string) => void): void {
  const tab = originTab;
  originTab = null;
  if (tab) focus(tab);
}
