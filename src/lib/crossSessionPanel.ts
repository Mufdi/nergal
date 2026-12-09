import type { CrossSessionConversation } from "@/stores/crossSession";

const STICK_THRESHOLD_PX = 8;

export function rowParticipants(
  conversation: CrossSessionConversation,
  activeSessionId: string | null,
): string[] {
  const { participants } = conversation;
  if (activeSessionId === null || !participants.includes(activeSessionId)) return [...participants];
  return [...participants.filter((p) => p !== activeSessionId), activeSessionId];
}

export function rowLabel(
  conversation: CrossSessionConversation,
  activeSessionId: string | null,
  nameOf: (id: string) => string,
): string {
  return rowParticipants(conversation, activeSessionId).map(nameOf).join(", ");
}

export function messageClock(epochSecs: number): string {
  const d = new Date(epochSecs * 1000);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export function messageFooter(
  own: boolean,
  epochSecs: number,
  status: "seen" | "delivered" | "queued",
): string {
  const clock = messageClock(epochSecs);
  if (!own) return clock;
  const label = status === "seen" ? "✓✓ seen" : status === "delivered" ? "✓ delivered" : "· queued";
  return `${clock} · ${label}`;
}

export function goToTargets(
  conversation: CrossSessionConversation,
  activeSessionId: string | null,
  knownSessions: ReadonlySet<string>,
): string[] {
  return conversation.participants.filter((p) => p !== activeSessionId && knownSessions.has(p));
}

export function goToHintLabel(targets: readonly string[], nameOf: (id: string) => string): string | null {
  if (targets.length === 0) return null;
  return targets.length === 1 ? nameOf(targets[0]) : "go to…";
}

export function summaryLine(conversation: CrossSessionConversation): string {
  if (conversation.status === "closed" && conversation.summary) return conversation.summary;
  return conversation.last_message_preview ?? "";
}

export function shouldMarkSeen(
  conversation: CrossSessionConversation,
  activeSessionId: string | null,
): boolean {
  if (activeSessionId && conversation.participants.includes(activeSessionId)) {
    return (conversation.unread_by[activeSessionId] ?? 0) > 0;
  }
  return conversation.unread;
}

export function goToHintVisible(target: string | null): boolean {
  return target !== null;
}

export function conversationSelector(key: string): string {
  return `[data-conversation-key="${key.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"]`;
}

export function goToTarget(
  conversation: CrossSessionConversation,
  activeSessionId: string | null,
  messages: readonly { from_session: string; created_at: number }[],
  knownSessions: ReadonlySet<string>,
): string | null {
  const others = conversation.participants.filter((p) => p !== activeSessionId);
  if (others.length === 0) return null;
  let newest: { from_session: string; created_at: number } | null = null;
  for (const m of messages) {
    if (!others.includes(m.from_session)) continue;
    if (!newest || m.created_at >= newest.created_at) newest = m;
  }
  const target = newest?.from_session ?? [...others].sort()[0];
  return knownSessions.has(target) ? target : null;
}

export interface GoToKeyEvent {
  code: string;
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  defaultPrevented: boolean;
  targetIsField: boolean;
}

export function isGoToKey(e: GoToKeyEvent, leaderPending: boolean): boolean {
  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  if (e.defaultPrevented || e.targetIsField || leaderPending) return false;
  return e.code === "KeyG" || e.key === "g";
}

export function shouldStickToBottom(
  prevScrollTop: number,
  prevScrollHeight: number,
  clientHeight: number,
): boolean {
  return prevScrollHeight - prevScrollTop - clientHeight <= STICK_THRESHOLD_PX;
}

export function scrollActionFor(
  prevKey: string | null,
  nextKey: string | null,
  stick: boolean,
): "bottom" | "keep" {
  if (prevKey !== nextKey) return "bottom";
  return stick ? "bottom" : "keep";
}
