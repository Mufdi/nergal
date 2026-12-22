export type NotificationKind = "input" | "attention" | "plan" | "idle" | "info" | "program";
export type NotificationLevel = "all" | "waiting" | "none";

export const LIMIT_MS = 300_000;

export type LastSent = Record<string, number>;

interface ShouldNotifyArgs {
  kind: NotificationKind;
  sessionId: string | null;
  level: string | undefined;
  focused: boolean | null;
  now: number;
  lastSent: LastSent;
}

interface Decision {
  send: boolean;
  lastSent: LastSent;
}

const RATE_LIMITED: ReadonlySet<NotificationKind> = new Set(["idle", "info"]);

export function sessionKeyPrefix(sessionId: string | null): string {
  return `${sessionId ?? ""}:`;
}

export function limitKey(sessionId: string | null, kind: NotificationKind): string {
  return `${sessionKeyPrefix(sessionId)}${kind}`;
}

export function shouldNotify({ kind, sessionId, level, focused, now, lastSent }: ShouldNotifyArgs): Decision {
  const drop: Decision = { send: false, lastSent };
  if (focused === true) return drop;
  if (level === "none") return drop;
  if (level !== "all" && kind === "info") return drop;
  if (!RATE_LIMITED.has(kind)) return { send: true, lastSent };

  const key = limitKey(sessionId, kind);
  const previous = lastSent[key];
  if (previous !== undefined && now - previous < LIMIT_MS) return drop;
  return { send: true, lastSent: { ...lastSent, [key]: now } };
}

export type NotificationSource =
  | { event: "stop"; backgroundTasks?: unknown[] | null }
  | { event: "notification"; notificationType?: string }
  | { event: "plan" | "question" | "task_completed" | "background_agent" | "permission_denied" };

export function notificationKindFor(source: NotificationSource): NotificationKind | null {
  switch (source.event) {
    case "stop": {
      const hasBackgroundAgent = (source.backgroundTasks ?? []).some(
        (t) => !(typeof t === "object" && t !== null && "command" in t),
      );
      return hasBackgroundAgent ? null : "idle";
    }
    case "notification":
      return source.notificationType === "permission_prompt" ||
        source.notificationType === "agent_needs_input"
        ? "attention"
        : "info";
    case "plan":
      return "plan";
    case "question":
      return "input";
    default:
      return "info";
  }
}
