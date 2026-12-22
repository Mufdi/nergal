export function WebviewSlot({ tabId }: { tabId: string }) {
  return <div data-browser-webview-slot="" data-browser-tab-id={tabId} className="absolute inset-0" />;
}
