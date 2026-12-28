import { isAgentInitiated, focusZoneAtom } from "@/stores/shortcuts";
import { appStore } from "@/stores/jotaiStore";
import { toggleLivePreview } from "@/stores/livePreview";
import { FRONTMATTER_PATTERN } from "@/lib/markdown/frontmatter";
import { activeTabAtom, setTabSubTabAction, tabStateMapAtom, type Tab } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

export type MarkdownMode = "source" | "preview";

export const PREVIEW_LIMIT = 262_144;
// micromark's autolink pass is quadratic in the length of a paragraph, so size alone does not bound
// the render: one pasted log with an open `[` took 36 s at 256 KB. At this budget (one run of 50,000
// characters) the worst log and URL shapes render in 0.9 to 1.9 s with production React in node.
export const PREVIEW_COST_BUDGET = 2_500_000_000;
export const FOCUS_FILE_VIEW_EVENT = "nergal:focus-file-view";
/// Cancelled by the mounted document view that takes the switch.
export const TOGGLE_DOC_EDIT_EVENT = "nergal:toggle-doc-edit";

export function isMarkdownPath(path: string): boolean {
  return /\.(md|markdown)$/i.test(path);
}

/// The sum of the squared lengths of the runs of lines without a blank line, fenced code left out.
/// A run counts from its first `[`: without one the autolink pass stays linear.
function renderCost(text: string): number {
  let cost = 0;
  let run = 0;
  let fence: string | null = null;
  const close = () => {
    cost += run * run;
    run = 0;
  };
  for (const line of text.split("\n")) {
    const marker = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line.trimEnd());
    if (fence) {
      if (marker && marker[1].startsWith(fence) && marker[2] === "") fence = null;
    } else if (marker && !(marker[1].startsWith("`") && marker[2].includes("`"))) {
      close();
      fence = marker[1];
    } else if (line.trim() === "") {
      close();
    } else if (run > 0) {
      run += line.length + 1;
    } else if (line.includes("[")) {
      run = line.length - line.indexOf("[") + 1;
    }
  }
  close();
  return cost;
}

export function previewRefusal(text: string): string | null {
  if (text.length > PREVIEW_LIMIT) return "This file is too large to preview (over 256 KB).";
  if (renderCost(text) > PREVIEW_COST_BUDGET) return "This file would take too long to preview.";
  return null;
}

export function fenceFrontmatter(text: string): string {
  const match = FRONTMATTER_PATTERN.exec(text);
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
  const sessionId = tab.sessionId ?? appStore.get(activeSessionIdAtom) ?? "";
  const leftPreview = appStore.get(tabStateMapAtom)[sessionId]?.tabs.find((t) => t.id === tab.tabId)?.data?.subTab === "preview";
  appStore.set(setTabSubTabAction, { tabId: tab.tabId, sessionId: tab.sessionId, subTab: "source" });
  if (leftPreview) focusShownViewAfterRender();
}

export function setMarkdownMode(tabId: string, mode: MarkdownMode): void {
  appStore.set(setTabSubTabAction, { tabId, subTab: mode });
  focusShownViewAfterRender();
}

function focusShownViewAfterRender(): void {
  if (appStore.get(focusZoneAtom) !== "panel" || isAgentInitiated()) return;
  // The shown view is only focusable once React has committed the new mode.
  requestAnimationFrame(() => document.dispatchEvent(new CustomEvent(FOCUS_FILE_VIEW_EVENT)));
}

export function toggleMarkdownPreview(): boolean {
  // Read live: an agent has no focus of its own, so it never switches the scratchpad.
  if (!isAgentInitiated() && document.activeElement?.closest('[data-floating-panel-id="scratchpad"]')) {
    toggleLivePreview();
    return true;
  }
  const tab = appStore.get(activeTabAtom);
  if (tab?.type === "obsidiannote" || tab?.type === "spec") {
    // An agent never opens an editor over the files of the user.
    if (isAgentInitiated()) return false;
    return !document.dispatchEvent(new CustomEvent(TOGGLE_DOC_EDIT_EVENT, { cancelable: true }));
  }
  if (!isMarkdownTab(tab)) return false;
  setMarkdownMode(tab.id, tab.data?.subTab === "preview" ? "source" : "preview");
  return true;
}
