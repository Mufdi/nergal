import { appStore } from "@/stores/jotaiStore";
import {
  browserAgentOpenTabAction,
  browserCloseTabAction,
  browserSessionsAtom,
} from "@/stores/browser";
import { pushMirrorNow } from "@/stores/browserAgent";
import {
  activePanelViewMapAtom,
  rightPanelCollapsedMapAtom,
  tabStateMapAtom,
} from "@/stores/rightPanel";
import { openPanel } from "@/stores/shortcuts";
import { activeSessionIdAtom } from "@/stores/workspace";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

function sessionId(args: Record<string, unknown>): string {
  const id = args.session_id;
  if (typeof id !== "string" || id === "") throw refuse("invalid_args", "session_id is required");
  return id;
}

// Only the first tab shows the panel: later agent tabs must not pull it away from what the user looks at.
function showBrowserPanel(sid: string): void {
  if (appStore.get(activeSessionIdAtom) === sid) {
    openPanel("browser", { focus: false });
    return;
  }
  appStore.set(tabStateMapAtom, (prev) => {
    const state = prev[sid] ?? { tabs: [], activeTabId: null, previewTabId: null };
    return { ...prev, [sid]: { ...state, activeTabId: null } };
  });
  appStore.set(activePanelViewMapAtom, (prev) => ({ ...prev, [sid]: "browser" }));
  appStore.set(rightPanelCollapsedMapAtom, (prev) => ({ ...prev, [sid]: false }));
}

export const browserHandlers: CtlHandlers = {
  "browser.tab-open": async (args) => {
    const sid = sessionId(args);
    if (typeof args.url !== "string") throw refuse("invalid_args", "url is required");
    const hadTabs = (appStore.get(browserSessionsAtom)[sid]?.tabs.length ?? 0) > 0;
    let tabId: string;
    try {
      tabId = appStore.set(browserAgentOpenTabAction, { sessionId: sid, url: args.url });
    } catch {
      throw refuse("invalid_args", "url must be an http or https URL");
    }
    if (!hadTabs) showBrowserPanel(sid);
    await pushMirrorNow(appStore, sid);
    const tab = appStore.get(browserSessionsAtom)[sid]?.tabs.find((t) => t.id === tabId);
    return { tab_id: tabId, url: tab?.url ?? args.url, title: tab?.title ?? "" };
  },
  "browser.tab-close": async (args) => {
    const sid = sessionId(args);
    const tabId = args.tab_id;
    if (typeof tabId !== "string") throw refuse("invalid_args", "tab_id is required");
    const tab = appStore.get(browserSessionsAtom)[sid]?.tabs.find((t) => t.id === tabId);
    if (!tab) throw refuse("no_such_tab", "no tab with that id in the session");
    appStore.set(browserCloseTabAction, { sessionId: sid, tabId });
    await pushMirrorNow(appStore, sid);
    return { tab_id: tabId, url: tab.url, title: tab.title ?? "" };
  },
};
