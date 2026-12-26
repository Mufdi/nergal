import { useAtomValue, useAtom, useStore } from "jotai";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ArrowLeft, MessagesSquare } from "lucide-react";
import {
  crossSessionConversationsAtom,
  crossSessionActiveConversationAtom,
  crossSessionMessagesAtom,
  openCrossSessionConversation,
  markCrossSessionConversationSeen,
  loadCrossSessionConversations,
  loadLiveSessions,
  type CrossSessionConversation,
} from "@/stores/crossSession";
import {
  liveSessionIdsAtom,
  sessionColorMapAtom,
  NEUTRAL_SESSION_COLOR,
  type SessionColor,
} from "@/stores/sessionColors";
import { workspacesAtom, activeSessionIdAtom, type Session } from "@/stores/workspace";
import { archivedWorkspacesAtom } from "@/stores/workspaceArchive";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { focusZoneAtom } from "@/stores/shortcuts";
import { leaderPendingAtom } from "@/stores/leader";
import { useOpenSession } from "@/components/layout/useSidebarController";
import { PickerDialog } from "@/components/ui/PickerDialog";
import { PanelHintFooter } from "@/components/ui/PanelHintFooter";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import {
  conversationSelector,
  goToHintLabel,
  goToTargets,
  isGoToKey,
  messageFooter,
  rowLabel,
  rowParticipants,
  scrollActionFor,
  shouldMarkSeen,
  shouldStickToBottom,
  summaryLine,
} from "@/lib/crossSessionPanel";
import type { SidebarRowHint } from "@/lib/sidebarHints";

const SCROLL_STEP_PX = 48;

const LIST_HINTS: SidebarRowHint[] = [
  { keys: ["arrowup", "arrowdown"], label: "move" },
  { keys: ["enter"], label: "open" },
];

function relativeTime(epochSecs: number): string {
  const delta = Math.max(0, Math.floor(Date.now() / 1000) - epochSecs);
  if (delta < 60) return `${delta}s`;
  if (delta < 3600) return `${Math.floor(delta / 60)}m`;
  if (delta < 86_400) return `${Math.floor(delta / 3600)}h`;
  return `${Math.floor(delta / 86_400)}d`;
}

function absoluteTime(epochSecs: number): string {
  return new Date(epochSecs * 1000).toLocaleString();
}

export function CrossSessionPanel() {
  const conversations = useAtomValue(crossSessionConversationsAtom);
  const [activeKey, setActiveKey] = useAtom(crossSessionActiveConversationAtom);
  const messageBundle = useAtomValue(crossSessionMessagesAtom);
  const liveIds = useAtomValue(liveSessionIdsAtom);
  const colorMap = useAtomValue(sessionColorMapAtom);
  const workspaces = useAtomValue(workspacesAtom);
  const archived = useAtomValue(archivedWorkspacesAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const store = useStore();
  const openSession = useOpenSession();
  const rootRef = useRef<HTMLDivElement>(null);
  const messagesRef = useRef<HTMLDivElement>(null);

  const sessionsById = useMemo(() => {
    const map = new Map<string, Session>();
    for (const ws of workspaces) for (const s of ws.sessions) map.set(s.id, s);
    return map;
  }, [workspaces]);

  const archivedNames = useMemo(
    () => new Map(archived.flatMap((ws) => ws.sessions).map((s) => [s.id, s.name])),
    [archived],
  );
  const nameOf = useCallback(
    (id: string) => sessionsById.get(id)?.name ?? archivedNames.get(id) ?? id.slice(0, 8),
    [sessionsById, archivedNames],
  );

  const conversation = useMemo(
    () => conversations.find((c) => c.key === activeKey) ?? null,
    [conversations, activeKey],
  );
  const threads = useMemo(
    () => (messageBundle.key === activeKey ? messageBundle.threads : []),
    [messageBundle, activeKey],
  );
  const allMessages = useMemo(() => threads.flatMap((t) => t.messages), [threads]);

  const knownSessions = useMemo(() => new Set(sessionsById.keys()), [sessionsById]);
  const targets = useMemo(
    () => (conversation ? goToTargets(conversation, activeSessionId, knownSessions) : []),
    [conversation, activeSessionId, knownSessions],
  );
  const [goPickerOpen, setGoPickerOpen] = useState(false);
  const goPickedRef = useRef(false);

  useEffect(() => {
    void loadCrossSessionConversations(store);
    void loadLiveSessions(store);
  }, [store]);

  const lastKeyRef = useRef<string | null>(null);

  const open = useCallback(
    (key: string) => {
      lastKeyRef.current = key;
      void openCrossSessionConversation(store, key);
    },
    [store],
  );

  const back = useCallback(() => {
    setActiveKey(null);
  }, [setActiveKey]);

  // The live auto-open selects the conversation WITHOUT marking it seen, so the
  // indicator persists until the user actually engages with the panel.
  const needsSeen = conversation ? shouldMarkSeen(conversation, activeSessionId) : false;
  const markActiveSeen = useCallback(() => {
    if (activeKey && needsSeen) void markCrossSessionConversationSeen(store, activeKey);
  }, [store, activeKey, needsSeen]);

  // onMouseDown/onFocus only fire on the initial engagement, not on later inbound
  // messages, so a message read live must re-mark the conversation seen. Keyed on
  // `needsSeen` rather than the messages: marking changes them, which looped.
  useEffect(() => {
    if (focusZone === "panel" && messageBundle.key === activeKey) markActiveSeen();
  }, [needsSeen, messageBundle.key, focusZone, activeKey, markActiveSeen]);

  // focusIfPanelZone only grabs focus when the panel zone is the intended target,
  // so a session-switch restore does not steal the terminal prompt (patterns.md §5.2).
  useEffect(() => {
    const timer = setTimeout(() => {
      const root = rootRef.current;
      if (!root) return;
      focusIfPanelZone(root);
      if (root.querySelector("[data-nav-selected='true']")) return;
      const target =
        (lastKeyRef.current && root.querySelector<HTMLElement>(conversationSelector(lastKeyRef.current))) ||
        root.querySelector<HTMLElement>("[data-nav-item]");
      target?.setAttribute("data-nav-selected", "true");
      target?.scrollIntoView({ block: "nearest" });
    }, 50);
    return () => clearTimeout(timer);
  }, [activeKey, conversations.length]);

  const stickRef = useRef(true);
  const prevKeyRef = useRef<string | null>(null);

  const onMessagesScroll = useCallback(() => {
    const el = messagesRef.current;
    if (el) stickRef.current = shouldStickToBottom(el.scrollTop, el.scrollHeight, el.clientHeight);
  }, []);

  useLayoutEffect(() => {
    const prevKey = prevKeyRef.current;
    prevKeyRef.current = activeKey;
    if (prevKey !== activeKey) stickRef.current = true;
    const el = messagesRef.current;
    if (!el) return;
    if (scrollActionFor(prevKey, activeKey, stickRef.current) === "bottom") {
      el.scrollTop = el.scrollHeight;
    }
  }, [activeKey, threads]);

  const latest = useRef({ targets, sessionsById, openSession });
  latest.current = { targets, sessionsById, openSession };

  // Window-level keyboard nav (patterns.md §5.2 + §1.4): the panel div rarely holds DOM
  // focus. Uses `e.key` not `e.code` because native WebKitGTK keydown does not reliably
  // populate `code` (matches the Spec/PR panels).
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const inField =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.getAttribute("contenteditable") === "true";
      if (e.altKey || e.ctrlKey || e.metaKey || inField) return;
      if (
        target?.closest("[data-focus-zone='sidebar']") ||
        target?.closest("[role='dialog']") ||
        target?.closest("[role='listbox']")
      )
        return;
      if (!target?.closest("[data-focus-zone='panel']")) return;
      const root = rootRef.current;
      if (!root) return;

      if (store.get(crossSessionActiveConversationAtom)) {
        if (e.key === "Backspace" || e.key === "ArrowLeft") {
          e.preventDefault();
          back();
        } else if (e.key === "ArrowDown") {
          e.preventDefault();
          messagesRef.current?.scrollBy({ top: SCROLL_STEP_PX });
        } else if (e.key === "ArrowUp") {
          e.preventDefault();
          messagesRef.current?.scrollBy({ top: -SCROLL_STEP_PX });
        } else if (
          isGoToKey(
            {
              code: e.code,
              key: e.key,
              ctrlKey: e.ctrlKey,
              altKey: e.altKey,
              metaKey: e.metaKey,
              shiftKey: e.shiftKey,
              defaultPrevented: e.defaultPrevented,
              targetIsField: inField,
            },
            store.get(leaderPendingAtom) !== null,
          )
        ) {
          const { targets: goTargets, sessionsById: byId, openSession: openIt } = latest.current;
          if (goTargets.length === 1) {
            const session = byId.get(goTargets[0]);
            if (session) {
              e.preventDefault();
              openIt(session);
            }
          } else if (goTargets.length > 1) {
            e.preventDefault();
            setGoPickerOpen(true);
          }
        }
        return;
      }

      const items = Array.from(root.querySelectorAll<HTMLElement>("[data-nav-item]"));
      if (items.length === 0) return;
      const selected = root.querySelector<HTMLElement>("[data-nav-selected='true']");
      const idx = selected ? items.indexOf(selected) : -1;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const next =
          e.key === "ArrowDown" ? Math.min(idx + 1, items.length - 1) : Math.max(idx - 1, 0);
        for (const item of items) item.removeAttribute("data-nav-selected");
        items[next].setAttribute("data-nav-selected", "true");
        items[next].scrollIntoView({ block: "nearest" });
      } else if (e.key === "Enter") {
        const key = selected?.dataset.conversationKey;
        if (key) {
          e.preventDefault();
          open(key);
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [store, back, open]);

  const goHint = goToHintLabel(targets, nameOf);

  if (activeKey) {
    const detailHints: SidebarRowHint[] = [
      { keys: ["backspace"], label: "back" },
      { keys: ["arrowup", "arrowdown"], label: "scroll" },
      ...(goHint ? [{ keys: ["g"], label: goHint }] : []),
    ];
    return (
      <TooltipProvider delay={0}>
        <div
          ref={rootRef}
          tabIndex={-1}
          className="flex h-full flex-col bg-card text-foreground outline-none"
          onMouseDown={markActiveSeen}
          onFocus={markActiveSeen}
        >
          <div className="flex items-center gap-2 border-b border-border/40 px-2.5 py-1.5">
            <button
              type="button"
              onClick={back}
              className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-muted-foreground hover:bg-muted hover:text-foreground"
            >
              <ArrowLeft size={13} /> Conversations
            </button>
            {conversation && (
              <span className="min-w-0 truncate text-[11px] font-medium">
                {rowLabel(conversation, activeSessionId, nameOf)}
              </span>
            )}
            {conversation && (
              <span className="ml-auto shrink-0 text-[10px] text-muted-foreground">{conversation.status}</span>
            )}
          </div>
          <div
            ref={messagesRef}
            onScroll={onMessagesScroll}
            className="min-h-0 flex-1 overflow-y-auto px-2.5 py-2"
          >
            {allMessages.length === 0 ? (
              <p className="py-6 text-center text-[11px] text-muted-foreground">No messages.</p>
            ) : (
              <ul className="flex flex-col gap-2">
                {threads.map(({ thread, messages }) => (
                  <ThreadBlock
                    key={thread.id}
                    thread={thread}
                    messages={messages}
                    activeSessionId={activeSessionId}
                    nameOf={nameOf}
                    colorMap={colorMap}
                  />
                ))}
              </ul>
            )}
          </div>
          <PanelHintFooter hints={detailHints} />
          <PickerDialog
            open={goPickerOpen}
            onOpenChange={(open) => {
              setGoPickerOpen(open);
              if (!open && !goPickedRef.current) requestAnimationFrame(() => rootRef.current?.focus());
              goPickedRef.current = false;
            }}
            title="Go to session"
            ariaLabel="Sessions to go to"
            confirmLabel="go"
            options={targets.map((id) => ({
              id,
              label: nameOf(id),
              dots: [(colorMap[id] ?? NEUTRAL_SESSION_COLOR).dot],
            }))}
            onPick={(option) => {
              goPickedRef.current = true;
              const session = sessionsById.get(option.id);
              if (session) openSession(session);
            }}
          />
        </div>
      </TooltipProvider>
    );
  }

  return (
    <TooltipProvider delay={0}>
      <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col bg-card text-foreground outline-none">
        {conversations.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 text-muted-foreground">
            <MessagesSquare size={20} className="opacity-50" />
            <p className="text-[11px]">No cross-session conversations yet.</p>
          </div>
        ) : (
          <ul className="min-h-0 flex-1 overflow-y-auto py-1">
            {conversations.map((c) => (
              <ConversationRow
                key={c.key}
                conversation={c}
                activeSessionId={activeSessionId}
                liveIds={liveIds}
                colorMap={colorMap}
                nameOf={nameOf}
                onOpen={() => open(c.key)}
              />
            ))}
          </ul>
        )}
        <PanelHintFooter hints={LIST_HINTS} />
      </div>
    </TooltipProvider>
  );
}

type ColorMap = Record<string, SessionColor>;

function ThreadBlock({
  thread,
  messages,
  activeSessionId,
  nameOf,
  colorMap,
}: {
  thread: { id: string; status: string; summary: string | null; opened_at: number | null; created_at: number };
  messages: {
    id: string;
    from_session: string;
    to_session: string;
    body: string;
    depth: number;
    agent_consumed_at: number | null;
    human_seen_at: number | null;
    created_at: number;
  }[];
  activeSessionId: string | null;
  nameOf: (id: string) => string;
  colorMap: ColorMap;
}) {
  const closed = thread.status === "closed";
  return (
    <>
      <li data-thread-separator className="flex flex-col items-center gap-0.5 py-1 text-[10px] text-muted-foreground">
        <div className="flex w-full items-center gap-2">
          <span className="h-px flex-1 bg-border/50" />
          <span className="shrink-0">
            Started {absoluteTime(thread.opened_at ?? thread.created_at)} · {thread.status}
          </span>
          <span className="h-px flex-1 bg-border/50" />
        </div>
        {closed && thread.summary && <p className="text-center italic">{thread.summary}</p>}
      </li>
      {messages.map((m) => {
        const own = !!activeSessionId && m.from_session === activeSessionId;
        const color = colorMap[m.from_session] ?? NEUTRAL_SESSION_COLOR;
        const delivered = m.agent_consumed_at != null;
        const seen = m.human_seen_at != null;
        return (
          <li key={m.id} className={`flex flex-col ${own ? "items-end" : "items-start"}`}>
            <div
              className={`max-w-[85%] rounded-lg border px-2.5 py-1.5 ${
                own ? "border-primary/50 bg-primary/25" : color.bubble
              }`}
            >
              <div className="mb-0.5 flex items-center gap-1.5 text-[10px]">
                <span className={`font-semibold ${color.text}`}>{nameOf(m.from_session)}</span>
                <span className="text-muted-foreground/50">→ {nameOf(m.to_session)}</span>
                <span className="ml-auto whitespace-nowrap text-muted-foreground/60">
                  hop {m.depth}
                </span>
              </div>
              <p className="whitespace-pre-wrap break-words text-[12px] leading-snug">{m.body}</p>
              <div className="mt-0.5 text-right text-[9px] text-muted-foreground/70">
                {messageFooter(own, m.created_at, seen ? "seen" : delivered ? "delivered" : "queued")}
              </div>
            </div>
          </li>
        );
      })}
    </>
  );
}

function ConversationRow({
  conversation,
  activeSessionId,
  liveIds,
  colorMap,
  nameOf,
  onOpen,
}: {
  conversation: CrossSessionConversation;
  activeSessionId: string | null;
  liveIds: Set<string>;
  colorMap: ColorMap;
  nameOf: (id: string) => string;
  onOpen: () => void;
}) {
  const shown = rowParticipants(conversation, activeSessionId);
  const unread = shouldMarkSeen(conversation, activeSessionId);
  const line = summaryLine(conversation);
  return (
    <li className="mx-1.5 my-0.5">
      <button
        type="button"
        data-nav-item
        data-conversation-key={conversation.key}
        onClick={onOpen}
        className="block w-full cursor-pointer rounded-lg px-2.5 py-2 text-left hover:bg-accent/50"
      >
      <div className="flex items-center gap-2">
        <div className="flex shrink-0 items-center gap-1">
          {shown.map((p) => {
            const live = liveIds.has(p);
            const state = `${nameOf(p)}, ${live ? "live" : "offline"}`;
            return (
              <Tooltip key={p}>
                <TooltipTrigger
                  render={
                    <span
                      role="img"
                      aria-label={state}
                      className={`size-2 rounded-full ${
                        live ? (colorMap[p] ?? NEUTRAL_SESSION_COLOR).dot : "border border-muted-foreground/50"
                      }`}
                    />
                  }
                />
                <TooltipContent side="bottom">{state}</TooltipContent>
              </Tooltip>
            );
          })}
        </div>
        <Tooltip>
          <TooltipTrigger
            render={
              <span className="truncate text-[12px] font-medium">{rowLabel(conversation, activeSessionId, nameOf)}</span>
            }
          />
          <TooltipContent side="bottom">{conversation.participants.map(nameOf).join(", ")}</TooltipContent>
        </Tooltip>
        {unread && (
          <Tooltip>
            <TooltipTrigger
              render={
                <span role="img" aria-label="Unread messages" className="size-1.5 shrink-0 rounded-full bg-primary" />
              }
            />
            <TooltipContent side="bottom">Unread messages</TooltipContent>
          </Tooltip>
        )}
        {conversation.last_message_at != null && (
          <Tooltip>
            <TooltipTrigger
              render={
                <span className="ml-auto shrink-0 text-[10px] text-muted-foreground/70">
                  {relativeTime(conversation.last_message_at)}
                </span>
              }
            />
            <TooltipContent side="bottom">{absoluteTime(conversation.last_message_at)}</TooltipContent>
          </Tooltip>
        )}
      </div>
      {line && <span className="mt-1 block truncate pl-4 text-[10px] text-muted-foreground">{line}</span>}
      </button>
    </li>
  );
}
