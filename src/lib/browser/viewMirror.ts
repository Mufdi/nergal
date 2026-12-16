import type { BrowserSessionState } from "@/stores/browser";

export interface MirrorTab {
  tab_id: string;
  url: string;
  title: string;
  render: "webview" | "iframe";
}

export interface ViewMirror {
  active_tab_id: string | null;
  tabs: MirrorTab[];
}

export function buildMirror(state: BrowserSessionState): ViewMirror {
  return {
    active_tab_id: state.activeTabId,
    tabs: state.tabs.map((t) => ({
      tab_id: t.id,
      url: t.url,
      title: t.title ?? "",
      render: t.render ?? "webview",
    })),
  };
}
