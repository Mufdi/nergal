import { peerDetail } from "@/lib/agentActivityPeer";
import { useEffect, useRef } from "react";
import { useAtomValue, useSetAtom, useStore } from "jotai";
import { Bot, Copy } from "lucide-react";
import {
  agentActivityAtom,
  agentActivityLoadingAtom,
  activityArgsText,
  activityResultLabel,
  activityRowText,
  activityCopyKey,
  activitySelectionStep,
  activityTimeLabel,
  loadAgentActivity,
  type AgentActivityEntry,
} from "@/stores/agentActivity";
import { invoke } from "@/lib/tauri";
import { toastsAtom } from "@/stores/toast";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { PanelHintFooter } from "@/components/ui/PanelHintFooter";
import type { SidebarRowHint } from "@/lib/sidebarHints";

const HINTS: SidebarRowHint[] = [
  { keys: ["arrowup", "arrowdown"], label: "move" },
  { keys: ["pageup", "pagedown"], label: "page" },
  { keys: ["enter"], label: "copy" },
];

const NAV_KEYS = ["ArrowDown", "ArrowUp", "PageDown", "PageUp"];

const CHIP_CLASS: Record<string, string> = {
  ok: "bg-green-500/15 text-green-400",
  error: "bg-red-500/15 text-red-400",
  refused: "bg-amber-500/15 text-amber-400",
  cancelled: "bg-muted text-muted-foreground",
};

export function AgentActivityPanel() {
  const store = useStore();
  const entries = useAtomValue(agentActivityAtom);
  const loading = useAtomValue(agentActivityLoadingAtom);
  const setToasts = useSetAtom(toastsAtom);
  const rootRef = useRef<HTMLDivElement>(null);
  const entriesRef = useRef<AgentActivityEntry[]>(entries);
  entriesRef.current = entries;
  const now = Date.now();

  function copyRow(entry: AgentActivityEntry) {
    const text = activityRowText(entry);
    // skipHistory: the confirmation would otherwise log "Copied" into the notification history.
    void invoke("terminal_clipboard_write", { text })
      .then(() => setToasts({ message: "Copied to clipboard", description: text, type: "success", skipHistory: true }))
      .catch(() => setToasts({ message: "Copy failed", type: "error", skipHistory: true }));
  }

  useEffect(() => {
    void loadAgentActivity(store);
  }, [store]);

  useEffect(() => {
    const timer = setTimeout(() => {
      const root = rootRef.current;
      if (!root) return;
      focusIfPanelZone(root);
      if (root.querySelector("[data-nav-selected='true']")) return;
      const first = root.querySelector<HTMLElement>("[data-nav-item]");
      first?.setAttribute("data-nav-selected", "true");
    }, 50);
    return () => clearTimeout(timer);
  }, [entries.length]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const editable = target?.closest("input, textarea, [contenteditable='true']") != null;
      const isCopy = activityCopyKey(e, editable);
      if (!NAV_KEYS.includes(e.key) && !isCopy) return;
      if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
      if (target?.closest("[data-focus-zone='sidebar']") || target?.closest("[role='dialog']")) return;
      if (!target?.closest("[data-focus-zone='panel']")) return;
      if (isCopy && target.closest("button, [role='button']")) return;
      const root = rootRef.current;
      if (!root) return;
      const items = Array.from(root.querySelectorAll<HTMLElement>("[data-nav-item]"));
      if (items.length === 0) return;
      const selected = root.querySelector<HTMLElement>("[data-nav-selected='true']");
      const idx = selected ? items.indexOf(selected) : -1;
      e.preventDefault();
      if (isCopy) {
        const entry = entriesRef.current[idx];
        if (entry) copyRow(entry);
        return;
      }
      const next = idx === -1 ? 0 : activitySelectionStep(e.key, idx, items.length);
      for (const item of items) item.removeAttribute("data-nav-selected");
      items[next].setAttribute("data-nav-selected", "true");
      items[next].scrollIntoView({ block: "nearest" });
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <TooltipProvider delay={0}>
      <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col bg-card text-foreground outline-none">
        {entries.length === 0 ? (
          loading ? (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-muted-foreground">
              <ProgressBar className="max-w-32" />
              <p className="text-[11px]">Loading agent activity…</p>
            </div>
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 text-muted-foreground">
              <Bot size={20} className="opacity-50" />
              <p className="text-[11px]">No agent activity yet.</p>
            </div>
          )
        ) : (
          <ul className="min-h-0 flex-1 overflow-y-auto py-1">
            {entries.map((entry) => {
              const args = activityArgsText(entry);
              return (
                <li key={entry.id} className="group/row relative mx-1.5 my-0.5">
                  <Tooltip>
                    <TooltipTrigger render={<div data-nav-item className="rounded-lg px-2.5 py-1.5" />}>
                      <div className="flex items-center gap-2">
                        <span className="shrink-0 text-[10px] tabular-nums text-muted-foreground/70">
                          {activityTimeLabel(entry.ts_ms, now)}
                        </span>
                        <span className="min-w-0 truncate text-xs font-medium">{entry.command}</span>
                        <span
                          className={`ml-auto shrink-0 rounded px-1.5 py-0.5 text-[10px] ${CHIP_CLASS[entry.outcome] ?? CHIP_CLASS.cancelled}`}
                        >
                          {activityResultLabel(entry)}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center gap-2 text-[10px] text-muted-foreground">
                        <span className="shrink-0 truncate">{entry.caller_label}</span>
                        {args && <span className="min-w-0 truncate opacity-70">{args}</span>}
                      </div>
                      {peerDetail(entry.peer) && (
                        <div className="mt-0.5 break-all text-[10px] text-muted-foreground/80">
                          {peerDetail(entry.peer)}
                        </div>
                      )}
                    </TooltipTrigger>
                    <TooltipContent side="left" className="flex max-w-xs flex-col items-start gap-0.5 break-all">
                      <span>{new Date(entry.ts_ms).toLocaleString()}</span>
                      <span>{`${entry.outcome}, confirmation ${entry.confirmation}, ${entry.duration_ms} ms`}</span>
                      {args && <span>{args}</span>}
                    </TooltipContent>
                  </Tooltip>
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <button
                          type="button"
                          tabIndex={-1}
                          aria-label="Copy row"
                          onClick={() => copyRow(entry)}
                          className="absolute bottom-1.5 right-2 flex size-5 items-center justify-center rounded text-muted-foreground opacity-0 transition-opacity hover:bg-secondary/60 hover:text-foreground group-hover/row:opacity-100 group-has-[[data-nav-selected='true']]/row:opacity-100"
                        />
                      }
                    >
                      <Copy size={12} />
                    </TooltipTrigger>
                    <TooltipContent side="left">Copy row</TooltipContent>
                  </Tooltip>
                </li>
              );
            })}
          </ul>
        )}
        <PanelHintFooter hints={HINTS} />
      </div>
    </TooltipProvider>
  );
}
