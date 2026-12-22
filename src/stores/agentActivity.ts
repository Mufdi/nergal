import { atom, type getDefaultStore } from "jotai";
import { invoke, listen } from "@/lib/tauri";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { shouldToast } from "@/lib/ctl/activityToast";
import { switchChangedMessage, type SwitchChangedEvent } from "@/lib/ctl/switchToast";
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
  peer?: string | null;
}

type ActivityEvent = AgentActivityEntry & { read_only: boolean };

const PAGE_SIZE = 200;
const MAX_ENTRIES = 1000;

export function activityTimeLabel(tsMs: number, nowMs: number): string {
  const d = new Date(tsMs);
  const now = new Date(nowMs);
  const pad = (n: number) => String(n).padStart(2, "0");
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  const sameDay =
    d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
  if (sameDay) return time;
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${time}`;
}

export function activityResultLabel(entry: AgentActivityEntry): string {
  if (entry.outcome === "ok") return "ok";
  return entry.error_reason ? `${entry.outcome}: ${entry.error_reason}` : entry.outcome;
}

const PAGE_STEP = 10;

export function activityArgsText(entry: AgentActivityEntry): string {
  return entry.args_summary === "{}" || entry.args_summary === "[]" ? "" : entry.args_summary;
}

export function activityRowText(entry: AgentActivityEntry): string {
  const d = new Date(entry.ts_ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  const stamp = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  return [stamp, entry.caller_label, entry.command, activityArgsText(entry), activityResultLabel(entry)]
    .filter((part) => part !== "")
    .join(" · ");
}

export function activitySelectionStep(key: string, index: number, count: number): number {
  const last = count - 1;
  if (key === "ArrowDown") return Math.min(index + 1, last);
  if (key === "ArrowUp") return Math.max(index - 1, 0);
  if (key === "PageDown") return Math.min(index + PAGE_STEP, last);
  if (key === "PageUp") return Math.max(index - PAGE_STEP, 0);
  return index;
}

export function activityCopyKey(
  e: { code: string; repeat: boolean; ctrlKey: boolean; altKey: boolean; metaKey: boolean; shiftKey: boolean },
  targetEditable: boolean,
): boolean {
  if (e.repeat || targetEditable || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  return e.code === "Enter" || e.code === "NumpadEnter" || e.code === "Space";
}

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

interface CtlNotice {
  kind: "worktree_denied";
  caller_label: string;
  request_id: string;
  requester: string;
}

const AGENT_TOAST_ID = "agent-activity";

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
              id: AGENT_TOAST_ID,
              literalTitle: true,
              message: `Agent refused: ${entry.command}`,
              description: `${entry.caller_label}${entry.error_reason ? ` (${entry.error_reason})` : ""}`,
              type: "info",
              action: viewAction,
            }
          : {
              id: AGENT_TOAST_ID,
              literalTitle: true,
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
        id: AGENT_TOAST_ID,
        literalTitle: true,
        message: switchChangedMessage(event),
        description: `by ${event.caller_label}`,
        type: "info",
        action: viewAction,
      });
    }),
  );

  unlisteners.push(
    await listen<CtlNotice>("ctl:notice", (notice) => {
      store.set(toastsAtom, {
        id: AGENT_TOAST_ID,
        literalTitle: true,
        message: "An agent denied a worktree request that is not its own",
        description: `${notice.caller_label} denied request ${notice.request_id} of session ${notice.requester}`,
        type: "info",
        action: viewAction,
      });
    }),
  );

  return unlisteners;
}
