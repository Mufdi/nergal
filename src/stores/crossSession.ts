import { atom, type getDefaultStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { invoke, listen } from "@/lib/tauri";
import { configAtom } from "./config";
import { sessionScopedMapAtom } from "./sessionScope";
import { liveSessionIdsAtom } from "./sessionColors";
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

export interface CrossSessionConversation {
  key: string;
  participants: string[];
  thread_ids: string[];
  status: string;
  last_message_at: number | null;
  last_message_preview: string | null;
  last_from: string | null;
  summary: string | null;
  unread: boolean;
  unread_by: Record<string, number>;
  pending_delivery?: boolean;
}

export interface CrossSessionConversationThread {
  thread: CrossSessionThread;
  messages: CrossSessionMessage[];
}

export const crossSessionBlinkAtom = atom<Record<string, number>>({});

const BLINK_MS = 10_000;
const blinkTimers = new Map<string, ReturnType<typeof setTimeout>>();

function startBlink(store: Store, key: string): void {
  const existing = blinkTimers.get(key);
  if (existing !== undefined) clearTimeout(existing);
  const expiresAt = Date.now() + BLINK_MS;
  store.set(crossSessionBlinkAtom, (prev) => ({ ...prev, [key]: expiresAt }));
  blinkTimers.set(
    key,
    setTimeout(() => {
      blinkTimers.delete(key);
      store.set(crossSessionBlinkAtom, ({ [key]: _expired, ...rest }) => rest);
    }, BLINK_MS),
  );
}

function clearBlinkTimers(): void {
  for (const timer of blinkTimers.values()) clearTimeout(timer);
  blinkTimers.clear();
}

export const crossSessionConversationsAtom = atom<CrossSessionConversation[]>([]);

export const crossSessionActiveConversationMapAtom = sessionScopedMapAtom<string>();

export const crossSessionActiveConversationAtom = atom(
  (get) => {
    const sessionId = get(activeSessionIdAtom);
    return sessionId ? (get(crossSessionActiveConversationMapAtom)[sessionId] ?? null) : null;
  },
  (get, set, key: string | null) => {
    const sessionId = get(activeSessionIdAtom);
    if (!sessionId) return;
    const { [sessionId]: _dropped, ...rest } = get(crossSessionActiveConversationMapAtom);
    set(crossSessionActiveConversationMapAtom, key === null ? rest : { ...rest, [sessionId]: key });
  },
);

/// The key travels with the threads so a reader can tell whether they belong to the open conversation.
export const crossSessionMessagesAtom = atom<{
  key: string | null;
  threads: CrossSessionConversationThread[];
}>({ key: null, threads: [] });

export function conversationKey(participants: readonly string[]): string {
  return [...new Set(participants)].sort().join("|");
}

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
    store.set(crossSessionUnreadMapAtom, counts ?? {});
  } catch (err) {
    console.warn("[crosssession] unread counts failed:", err);
  }
}

let conversationsRequestToken = 0;
let messagesRequestToken = 0;

export async function loadCrossSessionConversations(store: Store): Promise<void> {
  const token = ++conversationsRequestToken;
  try {
    const conversations = await invoke<CrossSessionConversation[]>("cross_session_conversations");
    if (token !== conversationsRequestToken) return;
    store.set(crossSessionConversationsAtom, conversations);
    const listed = new Set(conversations.map((c) => c.key));
    const map = store.get(crossSessionActiveConversationMapAtom);
    if (Object.values(map).some((key) => !listed.has(key))) {
      store.set(
        crossSessionActiveConversationMapAtom,
        Object.fromEntries(Object.entries(map).filter(([, key]) => listed.has(key))),
      );
    }
    const shown = store.get(crossSessionMessagesAtom).key;
    if (shown !== null && !listed.has(shown)) {
      store.set(crossSessionMessagesAtom, { key: null, threads: [] });
    }
  } catch (err) {
    console.warn("[crosssession] list conversations failed:", err);
  }
}

export async function loadLiveSessions(store: Store): Promise<void> {
  try {
    const ids = await invoke<string[]>("cross_session_live_sessions");
    store.set(liveSessionIdsAtom, new Set(ids));
  } catch (err) {
    console.warn("[crosssession] live sessions failed:", err);
  }
}

/// The user can switch session or conversation while the fetch is in flight; a late
/// result for a conversation that is no longer open, or one a newer fetch superseded,
/// must not overwrite the open one.
export async function fetchConversationMessages(store: Store, key: string): Promise<void> {
  const token = ++messagesRequestToken;
  try {
    const threads = await invoke<CrossSessionConversationThread[]>("cross_session_conversation_messages", {
      participants: key.split("|"),
    });
    if (token !== messagesRequestToken) return;
    if (store.get(crossSessionActiveConversationAtom) !== key) return;
    store.set(crossSessionMessagesAtom, { key, threads });
  } catch (err) {
    console.warn("[crosssession] conversation messages failed:", err);
  }
}

/// Select a conversation in the detail view WITHOUT marking it seen, for the live
/// auto-open while agents are messaging, so the unread indicator persists until
/// the user actually looks at the panel.
export async function selectCrossSessionConversationLive(store: Store, key: string): Promise<void> {
  if (!store.get(activeSessionIdAtom)) return;
  store.set(crossSessionActiveConversationAtom, key);
  await fetchConversationMessages(store, key);
}

/// Never touches `agent_consumed_at`: looking at the panel never cancels agent delivery.
export async function markCrossSessionConversationSeen(store: Store, key: string): Promise<void> {
  try {
    await invoke("cross_session_mark_conversation_seen", { participants: key.split("|") });
    await loadCrossSessionUnread(store);
  } catch (err) {
    console.warn("[crosssession] mark conversation seen failed:", err);
  }
}

export async function openCrossSessionConversation(store: Store, key: string): Promise<void> {
  await selectCrossSessionConversationLive(store, key);
  await markCrossSessionConversationSeen(store, key);
}

export const setupCrossSessionListeners = async (store: Store): Promise<UnlistenFn[]> => {
  // The list load runs first: it prunes keys that vanished, so a conversation that
  // was just deleted is never refetched.
  const refresh = async () => {
    void loadCrossSessionThreads(store);
    void loadCrossSessionUnread(store);
    void loadLiveSessions(store);
    await loadCrossSessionConversations(store);
    const active = store.get(crossSessionActiveConversationAtom);
    if (active) void fetchConversationMessages(store, active);
  };

  void refresh();

  const unlisteners: UnlistenFn[] = [];

  // Each session keeps its own open conversation, but the messages atom holds one;
  // reload on switch so the restored detail view is not empty.
  unlisteners.push(
    store.sub(activeSessionIdAtom, () => {
      const key = store.get(crossSessionActiveConversationAtom);
      if (key) void fetchConversationMessages(store, key);
    }),
  );

  // Auto-opening the panel stole it from whatever the user was using; the row icons blink instead.
  unlisteners.push(
    await listen<{ thread_id?: string; from?: string; to?: string; participants?: string[] }>(
      "crossmsg:new",
      (payload) => {
        if (!payload?.thread_id) {
          void refresh();
          return;
        }
        const participants =
          payload.participants && payload.participants.length > 0
            ? payload.participants
            : [payload.from, payload.to].filter((id): id is string => !!id);
        if (store.get(configAtom).cross_session?.enabled && participants.length > 0) {
          const key = conversationKey(participants);
          store.set(crossSessionActiveConversationMapAtom, (map) => {
            const next = { ...map };
            for (const id of participants) next[id] = key;
            return next;
          });
          startBlink(store, key);
        }
        void refresh();
      },
    ),
  );

  unlisteners.push(() => {
    clearBlinkTimers();
    store.set(crossSessionBlinkAtom, {});
  });

  unlisteners.push(await listen("session:liveness", () => void loadLiveSessions(store)));

  // An empty list means nothing changed; refreshing would re-trigger the seen marking.
  unlisteners.push(
    await listen<{ thread_ids?: string[] }>("crossmsg:human-seen", (payload) => {
      if (Array.isArray(payload?.thread_ids) && payload.thread_ids.length === 0) return;
      void refresh();
    }),
  );

  for (const event of [
    "crossmsg:threads-deleted",
    "crossmsg:agent-consumed",
    "crossmsg:requeued",
    "crossmsg:thread-closed",
    "crossmsg:thread-summarized",
  ]) {
    unlisteners.push(await listen(event, () => void refresh()));
  }
  return unlisteners;
};
