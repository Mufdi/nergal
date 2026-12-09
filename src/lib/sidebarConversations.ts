import { escapeHtml } from "@/lib/escapeHtml";
import type { CrossSessionConversation } from "@/stores/crossSession";
import { NEUTRAL_SESSION_COLOR, type SessionColor } from "@/stores/sessionColors";

const MAX_ICONS = 3;
const ALL_OPTION_ID = "all";
const ALL_OPTION_LABEL = "All conversations";

export const SIDEBAR_SELECTED_SESSION_SELECTOR =
  "[data-focus-zone='sidebar'] [data-nav-selected='true'][data-session-id]";

export function blinkingKeys(expiry: Readonly<Record<string, number>>, now: number): Set<string> {
  return new Set(Object.entries(expiry).filter(([, at]) => at > now).map(([key]) => key));
}

export interface RowConversationIcon {
  key: string;
  color: SessionColor;
  unread: number;
  blinking: boolean;
  dimmed: boolean;
  label: string;
}

function othersOf(sessionId: string, conversation: CrossSessionConversation): string[] {
  return conversation.participants.filter((p) => p !== sessionId);
}

function peerColor(
  sessionId: string,
  conversation: CrossSessionConversation,
  colors: Readonly<Record<string, SessionColor>>,
): SessionColor {
  const others = othersOf(sessionId, conversation);
  const peer =
    others.length === 1 ? others[0] : others.includes(conversation.last_from ?? "") ? conversation.last_from : others[0];
  return (peer && colors[peer]) || NEUTRAL_SESSION_COLOR;
}

function otherNames(
  sessionId: string,
  conversation: CrossSessionConversation,
  nameOf: (id: string) => string,
): string {
  return othersOf(sessionId, conversation).map(nameOf).join(", ");
}

export function rowConversationIcons(
  sessionId: string,
  conversations: readonly CrossSessionConversation[],
  colors: Readonly<Record<string, SessionColor>>,
  blinking: ReadonlySet<string>,
  nameOf: (id: string) => string,
): { icons: RowConversationIcon[]; overflow: number; overflowBlinking?: true } {
  const all = conversations
    .filter((c) => c.participants.includes(sessionId))
    .map((c) => ({
      icon: {
        key: c.key,
        color: peerColor(sessionId, c, colors),
        unread: c.unread_by[sessionId] ?? 0,
        blinking: blinking.has(c.key),
        dimmed: c.status === "closed",
        label: otherNames(sessionId, c, nameOf),
      },
      lastAt: c.last_message_at ?? 0,
    }));
  all.sort((a, b) => Number(b.icon.unread > 0) - Number(a.icon.unread > 0) || b.lastAt - a.lastAt);
  const hidden = all.slice(MAX_ICONS);
  return {
    icons: all.slice(0, MAX_ICONS).map((e) => e.icon),
    overflow: hidden.length,
    ...(hidden.some((e) => e.icon.blinking) ? { overflowBlinking: true as const } : {}),
  };
}

export function rowGlowColor(
  sessionId: string,
  conversations: readonly CrossSessionConversation[],
  colors: Readonly<Record<string, SessionColor>>,
  blinking: ReadonlySet<string>,
): SessionColor | null {
  let newest: CrossSessionConversation | null = null;
  for (const c of conversations) {
    if (!blinking.has(c.key) || !c.participants.includes(sessionId)) continue;
    if (!newest || (c.last_message_at ?? 0) >= (newest.last_message_at ?? 0)) newest = c;
  }
  return newest ? peerColor(sessionId, newest, colors) : null;
}

export interface ClearChatsOption {
  id: string;
  label: string;
  destructive?: boolean;
  conversations: CrossSessionConversation[];
}

export type ClearChatsPlan =
  | { kind: "none"; toast: string }
  | { kind: "confirm"; conversation: CrossSessionConversation; html: string }
  | { kind: "choose"; options: ClearChatsOption[] };

export function clearChatsPlan(
  sessionId: string,
  conversations: readonly CrossSessionConversation[],
  nameOf: (id: string) => string,
  hasPendingDelivery: (conversation: CrossSessionConversation) => boolean,
): ClearChatsPlan {
  const mine = conversations.filter((c) => c.participants.includes(sessionId));
  if (mine.length === 0) return { kind: "none", toast: "No conversations to clear" };
  if (mine.length === 1) {
    const conversation = mine[0];
    const name = escapeHtml(otherNames(sessionId, conversation, nameOf));
    const pending = hasPendingDelivery(conversation)
      ? " Messages still waiting to reach an agent will be dropped."
      : "";
    return {
      kind: "confirm",
      conversation,
      html: `Delete the conversation with <strong>${name}</strong> and all its messages? This cannot be undone.${pending}`,
    };
  }
  const names = mine.map((c) => otherNames(sessionId, c, nameOf));
  const taken = new Map<string, number>();
  for (const label of [...names, ALL_OPTION_LABEL]) taken.set(label, (taken.get(label) ?? 0) + 1);
  const peers: ClearChatsOption[] = mine.map((c, i) => ({
    id: c.key,
    label: (taken.get(names[i]) ?? 0) > 1 ? `${names[i]} (${othersOf(sessionId, c).map(shortId).join(", ")})` : names[i],
    conversations: [c],
  }));
  return {
    kind: "choose",
    options: [...peers, { id: ALL_OPTION_ID, label: ALL_OPTION_LABEL, destructive: true, conversations: [...mine] }],
  };
}

function shortId(id: string): string {
  return id.slice(0, 6);
}

export interface ClearChatsKeyEvent {
  code: string;
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  repeat: boolean;
  defaultPrevented: boolean;
  targetIsField: boolean;
}

export interface ClearChatsKeyContext {
  focusZone: string;
  leaderPending: boolean;
  dialogOpen: boolean;
  selectedSessionId: string | null;
  targetInMenu?: boolean;
}

export function isClearChatsKey(e: ClearChatsKeyEvent, ctx: ClearChatsKeyContext): boolean {
  if (e.code !== "KeyX" && e.key !== "x") return false;
  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  if (e.repeat || e.defaultPrevented || e.targetIsField) return false;
  if (ctx.focusZone !== "sidebar" || ctx.leaderPending || ctx.dialogOpen || ctx.targetInMenu) return false;
  return ctx.selectedSessionId !== null;
}
