import { appStore } from "@/stores/jotaiStore";
import {
  browserAgentOpenTabAction,
  browserCloseTabAction,
  browserSessionsAtom,
} from "@/stores/browser";
import { pushMirrorNow } from "@/stores/browserAgent";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

function sessionId(args: Record<string, unknown>): string {
  const id = args.session_id;
  if (typeof id !== "string" || id === "") throw refuse("invalid_args", "session_id is required");
  return id;
}

export const browserHandlers: CtlHandlers = {
  "browser.tab-open": async (args) => {
    const sid = sessionId(args);
    if (typeof args.url !== "string") throw refuse("invalid_args", "url is required");
    let tabId: string;
    try {
      tabId = appStore.set(browserAgentOpenTabAction, { sessionId: sid, url: args.url });
    } catch {
      throw refuse("invalid_args", "url must be an http or https URL");
    }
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
