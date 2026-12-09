import { getCurrentWindow } from "@tauri-apps/api/window";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { invoke } from "./tauri";
import {
  sessionKeyPrefix,
  shouldNotify,
  type LastSent,
  type NotificationKind,
} from "./notificationPolicy";

let lastSent: LastSent = {};

export async function notify(
  kind: NotificationKind | null,
  sessionId: string | null,
  title: string,
  body: string,
): Promise<void> {
  if (kind === null) return;
  try {
    const focused = await getCurrentWindow()
      .isFocused()
      .catch(() => null);
    // The decision and the lastSent write must stay in one synchronous step:
    // two events resolving the focus read together would otherwise both pass.
    const decision = shouldNotify({
      kind,
      sessionId,
      level: appStore.get(configAtom).notification_level,
      focused,
      now: Date.now(),
      lastSent,
    });
    lastSent = decision.lastSent;
    if (decision.send) await invoke("send_notification", { title, body });
  } catch {
    // silently ignore
  }
}

export function pruneNotificationLimits(sessionId: string): void {
  const prefix = sessionKeyPrefix(sessionId);
  lastSent = Object.fromEntries(Object.entries(lastSent).filter(([key]) => !key.startsWith(prefix)));
}
