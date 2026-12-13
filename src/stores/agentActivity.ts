import { atom, type getDefaultStore } from "jotai";
import { invoke, listen } from "@/lib/tauri";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { shouldToast } from "@/lib/ctl/activityToast";
import { toastsAtom } from "./toast";
import { activePanelViewAtom, expandRightPanelAtom, tabStateMapAtom } from "./rightPanel";
import { activeSessionIdAtom } from "./workspace";

type Store = ReturnType<typeof getDefaultStore>;

export interface AgentActivityEntry {
  id: number;
  ts_ms: number;
  transport: string;
  caller_kind: string;
  caller_session_id: string | null;
  caller_label: string;
  command: string;
  args_summary: string;
  destructive: boolean;
  confirmation: string;
  outcome: string;
  error_reason: string | null;
  duration_ms: number;
}

type ActivityEvent = AgentActivityEntry & { read_only: boolean };

interface SwitchChangedEvent {
  caller_label: string;
  enabled: boolean;
  free_mode: boolean;
}

const PAGE_SIZE = 200;
const MAX_ENTRIES = 1000;

export const agentActivityAtom = atom<AgentActivityEntry[]>([]);
export const agentActivityLoadingAtom = atom(false);

let lastRefusedToastAt: Record<string, number> = {};

export async function loadAgentActivity(store: Store): Promise<void> {
  store.set(agentActivityLoadingAtom, true);
  try {
    const rows = await invoke<AgentActivityEntry[]>("agent_activity_list", { limit: PAGE_SIZE, beforeId: null });
    const seen = new Set(rows.map((r) => r.id));
    const live = store.get(agentActivityAtom).filter((r) => !seen.has(r.id));
    store.set(agentActivityAtom, [...live, ...rows].sort((a, b) => b.id - a.id).slice(0, MAX_ENTRIES));
  } catch (err) {
    console.warn("[agent-activity] load failed:", err);
  } finally {
    store.set(agentActivityLoadingAtom, false);
  }
}

export function openAgentActivityView(store: Store): void {
  const sessionId = store.get(activeSessionIdAtom);
  if (sessionId) {
    store.set(tabStateMapAtom, (prev) => {
      const state = prev[sessionId] ?? { tabs: [], activeTabId: null, previewTabId: null };
      return { ...prev, [sessionId]: { ...state, activeTabId: null } };
    });
  }
  store.set(activePanelViewAtom, "agentactivity");
  store.set(expandRightPanelAtom, (n) => n + 1);
}

function switchMessage(event: SwitchChangedEvent): string {
  if (!event.enabled) return "Agent control disabled";
  return event.free_mode ? "Free mode enabled" : "Agent control enabled";
}

export async function setupAgentActivityListeners(store: Store): Promise<UnlistenFn[]> {
  const viewAction = { label: "View", onClick: () => openAgentActivityView(store) };
  const unlisteners: UnlistenFn[] = [];

  unlisteners.push(
    await listen<ActivityEvent>("ctl:activity", (entry) => {
      store.set(agentActivityAtom, (prev) =>
        prev.some((r) => r.id === entry.id) ? prev : [entry, ...prev].slice(0, MAX_ENTRIES),
      );
      const decision = shouldToast(
        { type: "activity", outcome: entry.outcome, read_only: entry.read_only, caller_label: entry.caller_label },
        lastRefusedToastAt,
        Date.now(),
      );
      lastRefusedToastAt = decision.lastRefusedToastAt;
      if (!decision.toast) return;
      store.set(
        toastsAtom,
        entry.outcome === "refused"
          ? {
              message: `Agent refused: ${entry.command}`,
              description: `${entry.caller_label}${entry.error_reason ? ` (${entry.error_reason})` : ""}`,
              type: "info",
              action: viewAction,
            }
          : {
              message: `Agent: ${entry.command}`,
              description: entry.caller_label,
              type: entry.outcome === "error" ? "error" : "info",
              action: viewAction,
            },
      );
    }),
  );

  unlisteners.push(
    await listen<SwitchChangedEvent>("ctl:switch-changed", (event) => {
      store.set(toastsAtom, {
        message: switchMessage(event),
        description: `by ${event.caller_label}`,
        type: "info",
        action: viewAction,
      });
    }),
  );

  return unlisteners;
}
