import { peerDetail } from "@/lib/agentActivityPeer";
import { useEffect, useRef } from "react";
import { useAtomValue, useStore } from "jotai";
import { Bot } from "lucide-react";
import {
  agentActivityAtom,
  agentActivityLoadingAtom,
  loadAgentActivity,
  type AgentActivityEntry,
} from "@/stores/agentActivity";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { PanelHintFooter } from "@/components/ui/PanelHintFooter";
import type { SidebarRowHint } from "@/lib/sidebarHints";

const HINTS: SidebarRowHint[] = [{ keys: ["arrowup", "arrowdown"], label: "move" }];

const CHIP_CLASS: Record<string, string> = {
  ok: "bg-green-500/15 text-green-400",
  error: "bg-red-500/15 text-red-400",
  refused: "bg-amber-500/15 text-amber-400",
  cancelled: "bg-muted text-muted-foreground",
};

function formatTime(tsMs: number): string {
  return new Date(tsMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function resultLabel(entry: AgentActivityEntry): string {
  if (entry.outcome === "ok") return "ok";
  return entry.error_reason ? `${entry.outcome}: ${entry.error_reason}` : entry.outcome;
}

export function AgentActivityPanel() {
  const store = useStore();
  const entries = useAtomValue(agentActivityAtom);
  const loading = useAtomValue(agentActivityLoadingAtom);
  const rootRef = useRef<HTMLDivElement>(null);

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
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      const target = e.target as HTMLElement | null;
      if (e.altKey || e.ctrlKey || e.metaKey) return;
      if (target?.closest("[data-focus-zone='sidebar']") || target?.closest("[role='dialog']")) return;
      if (!target?.closest("[data-focus-zone='panel']")) return;
      const root = rootRef.current;
      if (!root) return;
      const items = Array.from(root.querySelectorAll<HTMLElement>("[data-nav-item]"));
      if (items.length === 0) return;
      const selected = root.querySelector<HTMLElement>("[data-nav-selected='true']");
      const idx = selected ? items.indexOf(selected) : -1;
      const next = e.key === "ArrowDown" ? Math.min(idx + 1, items.length - 1) : Math.max(idx - 1, 0);
      e.preventDefault();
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
              <p className="text-[11px]">Loading agent activity</p>
            </div>
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 text-muted-foreground">
              <Bot size={20} className="opacity-50" />
              <p className="text-[11px]">No agent activity yet.</p>
            </div>
          )
        ) : (
          <ul className="min-h-0 flex-1 overflow-y-auto py-1">
            {entries.map((entry) => (
              <li key={entry.id} className="mx-1.5 my-0.5">
                <div data-nav-item className="rounded-lg px-2.5 py-1.5">
                  <div className="flex items-center gap-2">
                    <span className="shrink-0 text-[10px] tabular-nums text-muted-foreground/70">
                      {formatTime(entry.ts_ms)}
                    </span>
                    <span className="min-w-0 truncate text-[12px] font-medium">{entry.command}</span>
                    <Tooltip>
                      <TooltipTrigger
                        render={
                          <span
                            className={`ml-auto shrink-0 rounded px-1.5 py-0.5 text-[10px] ${CHIP_CLASS[entry.outcome] ?? CHIP_CLASS.cancelled}`}
                          >
                            {resultLabel(entry)}
                          </span>
                        }
                      />
                      <TooltipContent side="bottom">
                        {`${entry.outcome}, confirmation ${entry.confirmation}, ${entry.duration_ms} ms`}
                      </TooltipContent>
                    </Tooltip>
                  </div>
                  <div className="mt-0.5 flex items-center gap-2 text-[10px] text-muted-foreground">
                    <span className="shrink-0 truncate">{entry.caller_label}</span>
                    {entry.args_summary && <span className="min-w-0 truncate opacity-70">{entry.args_summary}</span>}
                  </div>
                  {peerDetail(entry.peer) && (
                    <div className="mt-0.5 break-all text-[10px] text-muted-foreground/80">
                      {peerDetail(entry.peer)}
                    </div>
                  )}
                </div>
              </li>
            ))}
          </ul>
        )}
        <PanelHintFooter hints={HINTS} />
      </div>
    </TooltipProvider>
  );
}
