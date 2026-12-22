import { invoke } from "@/lib/tauri";
import { browserActiveTabAtom } from "@/stores/browser";
import { appStore } from "@/stores/jotaiStore";

export function releaseBrowserPageFocus(): void {
  const tab = appStore.get(browserActiveTabAtom);
  if (tab?.render !== "webview") return;
  Promise.resolve(invoke("browser_webview_release_focus", { tabId: tab.id })).catch(() => {});
}
