import { isAgentInitiated, focusZoneAtom } from "@/stores/shortcuts";
import { appStore } from "@/stores/jotaiStore";
import { activeTabAtom, setTabSubTabAction, type Tab } from "@/stores/rightPanel";

export type MarkdownMode = "source" | "preview";

export const PREVIEW_LIMIT = 262_144;
export const FOCUS_FILE_VIEW_EVENT = "nergal:focus-file-view";

export function isMarkdownPath(path: string): boolean {
  return /\.(md|markdown)$/i.test(path);
}

export function fenceFrontmatter(text: string): string {
  const match = /^---\r?\n(?:([\s\S]*?)\r?\n)??---(?=\r?\n|$)/.exec(text);
  if (!match) return text;
  const block = match[1] ?? "";
  // A fence longer than any tilde run inside cannot be closed by the block itself.
  const longest = (block.match(/~+/g) ?? []).reduce((max, run) => Math.max(max, run.length), 0);
  const fence = "~".repeat(Math.max(4, longest + 1));
  return `${fence}yaml\n${block}\n${fence}${text.slice(match[0].length)}`;
}

export function isMarkdownTab(tab: Tab | null | undefined): tab is Tab {
  return tab?.type === "file" && typeof tab.data?.path === "string" && isMarkdownPath(tab.data.path);
}

export function showSourceForLineOpen(tab: { tabId: string; path: string; sessionId?: string }, line: number | null | undefined): void {
  if (typeof line !== "number" || !isMarkdownPath(tab.path)) return;
  appStore.set(setTabSubTabAction, { tabId: tab.tabId, sessionId: tab.sessionId, subTab: "source" });
}

export function setMarkdownMode(tabId: string, mode: MarkdownMode): void {
  appStore.set(setTabSubTabAction, { tabId, subTab: mode });
  if (appStore.get(focusZoneAtom) !== "panel" || isAgentInitiated()) return;
  // The shown view is only focusable once React has committed the new mode.
  requestAnimationFrame(() => document.dispatchEvent(new CustomEvent(FOCUS_FILE_VIEW_EVENT)));
}

export function toggleMarkdownPreview(): boolean {
  const tab = appStore.get(activeTabAtom);
  if (!isMarkdownTab(tab)) return false;
  setMarkdownMode(tab.id, tab.data?.subTab === "preview" ? "source" : "preview");
  return true;
}
