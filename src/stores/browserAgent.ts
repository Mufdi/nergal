import { atom } from "jotai";
import type { createStore } from "jotai";
import { invoke, listen } from "@/lib/tauri";
import { buildMirror } from "@/lib/browser/viewMirror";
import { indicatorView } from "@/lib/browser/agentIndicator";
import { browserAgentOpenTabAction, browserSessionsAtom, browserNoticeAtom } from "./browser";
import { onSessionPruned, sessionScopedMapAtom } from "./sessionScope";
import { activeSessionIdAtom } from "./workspace";

export interface AgentState {
  enabled: boolean;
  state: "idle" | "active";
  lastActionAt: number;
  dialog?: { kind: string; message: string };
}

export const browserAgentStateAtom = sessionScopedMapAtom<AgentState>();

type Store = ReturnType<typeof createStore>;

interface AgentStatePayload {
  session_id: string;
  enabled: boolean;
  state: "idle" | "active";
  last_action_at?: number;
  dialog?: { type?: string; kind?: string; message: string } | null;
}

interface AccessSnapshot {
  enabled: boolean;
  state?: "idle" | "active";
  lastActionAt?: number;
  last_action_at?: number;
  dialog?: AgentStatePayload["dialog"];
}

function toAgentState(snapshot: AccessSnapshot, now: number): AgentState {
  const state = snapshot.state === "active" ? "active" : "idle";
  const dialog = snapshot.dialog
    ? { kind: snapshot.dialog.kind ?? snapshot.dialog.type ?? "alert", message: snapshot.dialog.message }
    : undefined;
  return {
    enabled: snapshot.enabled,
    state,
    // The backend owns the 3-second tail and sends `idle` when it ends, so an idle snapshot never keeps a tail of its own.
    lastActionAt: snapshot.lastActionAt ?? snapshot.last_action_at ?? (state === "active" ? now : 0),
    dialog,
  };
}

const lastPushed = new Map<string, string>();

async function pushMirror(store: Store, sessionId: string): Promise<void> {
  const state = store.get(browserSessionsAtom)[sessionId];
  if (!state) return;
  const mirror = buildMirror(state);
  const serialized = JSON.stringify(mirror);
  if (lastPushed.get(sessionId) === serialized) return;
  lastPushed.set(sessionId, serialized);
  try {
    await invoke("browser_agent_view_set", {
      sessionId,
      activeTabId: mirror.active_tab_id,
      tabs: mirror.tabs,
    });
  } catch {
    lastPushed.delete(sessionId);
  }
}

export function pushMirrorNow(store: Store, sessionId: string): Promise<void> {
  return pushMirror(store, sessionId);
}

export function startMirrorPush(store: Store): () => void {
  let scheduled = false;
  const flush = () => {
    scheduled = false;
    for (const sessionId of Object.keys(store.get(browserSessionsAtom))) {
      void pushMirror(store, sessionId);
    }
  };
  const schedule = () => {
    if (scheduled) return;
    scheduled = true;
    queueMicrotask(flush);
  };
  const unsubscribe = store.sub(browserSessionsAtom, schedule);
  schedule();
  return () => {
    unsubscribe();
    lastPushed.clear();
  };
}

export async function loadAgentAccess(store: Store, sessionId: string): Promise<void> {
  const snapshot = await invoke<AccessSnapshot>("browser_agent_access_get", { sessionId });
  store.set(browserAgentStateAtom, (prev) => ({
    ...prev,
    [sessionId]: toAgentState(snapshot, Date.now()),
  }));
}

export async function listenAgentState(store: Store): Promise<() => void> {
  return listen<AgentStatePayload>("browser:agent-state", (payload) => {
    store.set(browserAgentStateAtom, (prev) => ({
      ...prev,
      [payload.session_id]: toAgentState(payload, Date.now()),
    }));
  });
}

interface AgentNewWindowPayload {
  session?: string;
  session_id?: string;
  from_tab: string;
  url: string;
}

export async function listenAgentNewWindow(store: Store): Promise<() => void> {
  return listen<AgentNewWindowPayload>("browser:agent-new-window", (payload) => {
    const sessionId = payload.session ?? payload.session_id;
    if (!sessionId) return;
    try {
      const tabId = store.set(browserAgentOpenTabAction, { sessionId, url: payload.url });
      void pushMirror(store, sessionId).then(() =>
        invoke("browser_agent_tab_opened", {
          sessionId,
          fromTab: payload.from_tab,
          tabId,
          url: payload.url,
        }),
      ).catch(() => {});
    } catch {
      store.set(browserNoticeAtom, `Could not open ${payload.url} in a new tab for the agent.`);
    }
  });
}

export function startBrowserAgentBridge(store: Store): () => void {
  const stopMirror = startMirrorPush(store);
  let disposed = false;
  const unlistens: Array<() => void> = [];
  for (const start of [listenAgentState, listenAgentNewWindow]) {
    void start(store).then((unlisten) => {
      if (disposed) unlisten();
      else unlistens.push(unlisten);
    });
  }
  return () => {
    disposed = true;
    stopMirror();
    for (const unlisten of unlistens) unlisten();
  };
}

export const setAgentAccessAction = atom(
  null,
  async (_get, set, params: { sessionId: string; enabled: boolean }) => {
    await invoke("browser_agent_access_set", { sessionId: params.sessionId, enabled: params.enabled });
    const snapshot = await invoke<AccessSnapshot>("browser_agent_access_get", { sessionId: params.sessionId });
    set(browserAgentStateAtom, (prev) => ({
      ...prev,
      [params.sessionId]: toAgentState(snapshot, Date.now()),
    }));
  },
);

export const stopAgentAction = atom(null, async (_get, _set, sessionId: string) => {
  await invoke("browser_agent_stop", { sessionId });
});

export function indicatedSessions(states: Record<string, AgentState>, now: number): string[] {
  return Object.entries(states)
    .filter(([, s]) => indicatorView(s, now).chip)
    .map(([id]) => id);
}

export const stopIndicatedAgentsAction = atom(null, async (get, set) => {
  const ids = indicatedSessions(get(browserAgentStateAtom), Date.now());
  await Promise.all(ids.map((id) => set(stopAgentAction, id)));
});

export const activeAgentStateAtom = atom<AgentState | null>((get) => {
  const sid = get(activeSessionIdAtom);
  return sid ? (get(browserAgentStateAtom)[sid] ?? null) : null;
});

onSessionPruned((sessionId) => {
  Promise.resolve(invoke("browser_agent_session_closed", { sessionId })).catch(() => {});
});
