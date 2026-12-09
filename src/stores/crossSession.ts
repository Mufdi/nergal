import { atom, type getDefaultStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { invoke, listen } from "@/lib/tauri";
import { activePanelViewAtom, expandRightPanelAtom } from "./rightPanel";
import { configAtom } from "./config";
import { sessionScopedMapAtom } from "./sessionScope";
import { activeSessionIdAtom } from "./workspace";

type Store = ReturnType<typeof getDefaultStore>;

/// Mirrors `db::CrossSessionThread` (snake_case serialize).
export interface CrossSessionThread {
  id: string;
  originator_session: string;
  participants: string[];
  status: string;
  max_hops: number;
  msg_count: number;
  deadline_at: number | null;
  created_at: number;
  summary: string | null;
  summarized_at: number | null;
  opened_at: number | null;
}

/// Mirrors `db::CrossSessionMessage`.
export interface CrossSessionMessage {
  id: string;
  thread_id: string;
  from_session: string;
  to_session: string;
  body: string;
  depth: number;
  dedup_key: string;
  agent_consumed_at: number | null;
  human_seen_at: number | null;
  created_at: number;
}

/// All threads (the panel roster), newest-first.
export const crossSessionThreadsAtom = atom<CrossSessionThread[]>([]);

/// Per-session human-unread counts (drives the SessionRow badge). Keyed by
/// `to_session`. Independent of agent delivery (`agent_consumed_at`).
export const crossSessionUnreadMapAtom = sessionScopedMapAtom<number>();

/// Session ids that participate in at least one ACTIVE (non-closed) thread —
/// drives the "this session is in a live conversation" indicator on every
/// participant (sender AND recipient), independent of unread state.
export const crossSessionActiveParticipantsAtom = atom<Set<string>>((get) => {
  const set = new Set<string>();
  for (const t of get(crossSessionThreadsAtom)) {
    if (t.status === "active") for (const p of t.participants) set.add(p);
  }
  return set;
});

export const crossSessionActiveThreadMapAtom = sessionScopedMapAtom<string>();

/// The thread open in the detail view of the active session (null = list view).
export const crossSessionActiveThreadAtom = atom(
  (get) => {
    const sessionId = get(activeSessionIdAtom);
    return sessionId ? (get(crossSessionActiveThreadMapAtom)[sessionId] ?? null) : null;
  },
  (get, set, threadId: string | null) => {
    const sessionId = get(activeSessionIdAtom);
    if (!sessionId) return;
    const { [sessionId]: _dropped, ...rest } = get(crossSessionActiveThreadMapAtom);
    set(crossSessionActiveThreadMapAtom, threadId === null ? rest : { ...rest, [sessionId]: threadId });
  },
);

/// Messages of the thread named by `threadId`, oldest-first. The id travels with
/// the messages so a reader can tell whether they belong to the open thread.
export const crossSessionMessagesAtom = atom<{
  threadId: string | null;
  messages: CrossSessionMessage[];
}>({ threadId: null, messages: [] });

let threadsRequestToken = 0;

export async function loadCrossSessionThreads(store: Store): Promise<void> {
  const token = ++threadsRequestToken;
  try {
    const threads = await invoke<CrossSessionThread[]>("cross_session_list_threads");
    if (token !== threadsRequestToken) return;
    store.set(crossSessionThreadsAtom, threads);
  } catch (err) {
    console.warn("[crosssession] list threads failed:", err);
  }
}

export async function loadCrossSessionUnread(store: Store): Promise<void> {
  try {
    const counts = await invoke<Record<string, number>>("cross_session_unread_counts");
    store.set(crossSessionUnreadMapAtom, counts);
  } catch (err) {
    console.warn("[crosssession] unread counts failed:", err);
  }
}

/// Select a thread in the detail view WITHOUT marking it seen — for the live
/// auto-open while agents are messaging, so the unread indicator persists until
/// the user actually looks at the panel.
export async function selectCrossSessionThreadLive(store: Store, threadId: string): Promise<void> {
  if (!store.get(activeSessionIdAtom)) return;
  store.set(crossSessionActiveThreadAtom, threadId);
  await fetchCrossSessionMessages(store, threadId);
}

/// The user can switch session or thread while the fetch is in flight; a late
/// result for a thread that is no longer open must not overwrite the open one.
async function fetchCrossSessionMessages(store: Store, threadId: string): Promise<void> {
  try {
    const messages = await invoke<CrossSessionMessage[]>("cross_session_thread_messages", {
      threadId,
    });
    if (store.get(crossSessionActiveThreadAtom) !== threadId) return;
    store.set(crossSessionMessagesAtom, { threadId, messages });
  } catch (err) {
    console.warn("[crosssession] select thread failed:", err);
  }
}

/// Mark a thread human-seen (clears the unread badge). Never touches
/// `agent_consumed_at` — looking at the panel never cancels agent delivery.
export async function markCrossSessionSeen(store: Store, threadId: string): Promise<void> {
  try {
    await invoke("cross_session_mark_seen", { threadId });
    await loadCrossSessionUnread(store);
  } catch (err) {
    console.warn("[crosssession] mark seen failed:", err);
  }
}

/// Open a thread in the detail view from an explicit user gesture: select it AND
/// mark it human-seen (clears the unread badge).
export async function openCrossSessionThread(store: Store, threadId: string): Promise<void> {
  await selectCrossSessionThreadLive(store, threadId);
  await markCrossSessionSeen(store, threadId);
}

export const setupCrossSessionListeners = async (store: Store): Promise<UnlistenFn[]> => {
  const refresh = () => {
    void loadCrossSessionThreads(store);
    void loadCrossSessionUnread(store);
    const active = store.get(crossSessionActiveThreadAtom);
    if (active) {
      void fetchCrossSessionMessages(store, active);
    }
  };

  // Initial hydrate so the badge + panel reflect history on launch.
  refresh();

  const unlisteners: UnlistenFn[] = [];

  // Each session keeps its own open thread, but the messages atom holds one
  // thread; reload on switch so the restored detail view is not empty.
  unlisteners.push(
    store.sub(activeSessionIdAtom, () => {
      const threadId = store.get(crossSessionActiveThreadAtom);
      if (threadId) void fetchCrossSessionMessages(store, threadId);
    }),
  );

  // A new message: refresh, then SOFT-open the panel to the live thread. Soft =
  // expand + select the thread (so it streams in), but only when the right panel
  // is collapsed or already on Cross-session — never override a panel the user
  // deliberately switched to, never steal keyboard focus, never lock the panel.
  // The user stays free to type in the terminal, change the panel, or move focus.
  unlisteners.push(
    await listen<{ thread_id?: string; from?: string; to?: string }>("crossmsg:new", (payload) => {
      refresh();
      const threadId = payload?.thread_id;
      if (!threadId) return;
      if (!store.get(configAtom).cross_session?.enabled) return;
      const participants = [payload?.from, payload?.to].filter((id): id is string => !!id);
      if (participants.length > 0) {
        store.set(crossSessionActiveThreadMapAtom, (map) => {
          const next = { ...map };
          for (const id of participants) next[id] = threadId;
          return next;
        });
      }
      const activeSession = store.get(activeSessionIdAtom);
      if (activeSession && participants.includes(activeSession)) {
        void fetchCrossSessionMessages(store, threadId);
      }
      const currentView = store.get(activePanelViewAtom);
      if (currentView === null || currentView === "crosssession") {
        store.set(activePanelViewAtom, "crosssession");
        store.set(expandRightPanelAtom, (n) => n + 1);
      }
    }),
  );

  unlisteners.push(
    await listen<{ thread_ids?: string[] }>("crossmsg:threads-deleted", (payload) => {
      const deleted = new Set(payload?.thread_ids ?? []);
      if (deleted.size > 0) {
        store.set(crossSessionActiveThreadMapAtom, (map) => {
          const next: Record<string, string> = {};
          for (const [sessionId, threadId] of Object.entries(map)) {
            if (!deleted.has(threadId)) next[sessionId] = threadId;
          }
          return next;
        });
        const open = store.get(crossSessionMessagesAtom).threadId;
        if (open && deleted.has(open)) {
          store.set(crossSessionMessagesAtom, { threadId: null, messages: [] });
        }
      }
      refresh();
    }),
  );

  for (const event of [
    "crossmsg:agent-consumed",
    "crossmsg:requeued",
    "crossmsg:human-seen",
    "crossmsg:thread-closed",
    "crossmsg:thread-summarized",
  ]) {
    unlisteners.push(await listen(event, refresh));
  }
  return unlisteners;
};
