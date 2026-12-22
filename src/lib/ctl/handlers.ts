import { browserHandlers } from "./browserHandlers";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import { invoke } from "@/lib/tauri";
import { resolveSessionOpen } from "@/lib/collapsedSidebar";
import type { SessionPlacement } from "@/lib/sessionOpenIntent";
import {
  activeSessionIdAtom,
  freshSessionsAtom,
  sessionLaunchModeAtom,
  sessionTabIdsAtom,
  workspacesAtom,
  type Session,
} from "@/stores/workspace";
import { activateApprovedSession, type ActivationKind } from "@/stores/worktreeGate";
import { openSessionAction } from "@/stores/sessionPlacement";
import { themeList, themeSetPlan } from "./themeHandlers";
import { internalHandlers } from "./internalHandlers";
import { layoutHandlers } from "./layoutHandlers";
import { keymapHandlers } from "./keymapHandlers";
import { appearanceHandlers } from "./appearanceHandlers";
import { notificationHandlers } from "./notificationHandlers";
import { scratchpadHandlers } from "./scratchpadHandlers";
import { runUiAction } from "./uiAction";
import type { CtlHandlers } from "./runRequest";

function placementOf(raw: unknown): SessionPlacement {
  return raw === "side" || raw === "beside" ? "beside" : "focused";
}

async function paneCapacity(placement: SessionPlacement): Promise<number> {
  if (placement !== "beside") return 1;
  const { measurePaneCapacity } = await import("@/components/terminal/paneRoom");
  return measurePaneCapacity();
}

function findSession(sessionId: unknown): Session {
  for (const ws of appStore.get(workspacesAtom)) {
    const found = ws.sessions.find((s) => s.id === sessionId);
    if (found) return found;
  }
  throw new Error(`session ${String(sessionId)} is not loaded in the app`);
}

async function openSession(args: Record<string, unknown>): Promise<unknown> {
  const session = findSession(args.session_id);
  const placement = placementOf(args.placement);
  const { hasTerminal } = await import("@/components/terminal/terminalService");
  const outcome = resolveSessionOpen({
    status: session.status,
    fresh: appStore.get(freshSessionsAtom).has(session.id),
    hasTerminal: hasTerminal(session.id),
  });
  if (outcome === "transcript") {
    const { openTabAction } = await import("@/stores/rightPanel");
    appStore.set(openTabAction, {
      tab: {
        id: `transcript-${session.id}`,
        type: "transcript",
        label: `Transcript: ${session.name}`,
        data: { sessionId: session.id },
      },
      isPinned: true,
    });
    return { session_id: session.id, opened: "transcript" };
  }
  const result = appStore.set(openSessionAction, {
    sessionId: session.id,
    placement,
    capacity: await paneCapacity(placement),
  });
  if (result === "no-room") throw new Error("no room for another pane");
  if (outcome === "open-resume") {
    appStore.set(sessionLaunchModeAtom, (prev) => ({ ...prev, [session.id]: "continue" }));
  }
  return { session_id: session.id, opened: outcome === "open-resume" ? "resumed" : "focused" };
}

async function closeSession(args: Record<string, unknown>): Promise<unknown> {
  const sessionId = String(args.session_id);
  if (!appStore.get(sessionTabIdsAtom).includes(sessionId)) {
    const error = new Error(`session ${sessionId} has no open tab`);
    error.name = "not_open";
    throw error;
  }
  const { softCloseSessionAction } = await import("@/stores/sessionTabs");
  appStore.set(softCloseSessionAction, sessionId);
  return { session_id: sessionId, closed: true };
}

async function activateNew(args: Record<string, unknown>): Promise<unknown> {
  const session = args.session as Session;
  const kind = (args.kind === "resume" ? "resume" : "create") as ActivationKind;
  const placement = placementOf(args.placement);
  activateApprovedSession(appStore, session, kind, placement, await paneCapacity(placement));
  return { session_id: session.id, kind };
}

export const ctlHandlers: CtlHandlers = {
  "theme.list": () => {
    const config = appStore.get(configAtom);
    return themeList(config.theme_mode, config.custom_themes);
  },
  "theme.set": async (args) => {
    const plan = themeSetPlan(String(args.id), appStore.get(configAtom).custom_themes);
    if ("error" in plan) {
      const error = new Error(`unknown theme ${String(args.id)}`);
      error.name = plan.error;
      throw error;
    }
    await invoke("save_config", { config: plan });
    return { theme_mode: plan.theme_mode };
  },
  "session.open": openSession,
  "session.close": closeSession,
  "session.tabs": () => ({ session_ids: appStore.get(sessionTabIdsAtom), active: appStore.get(activeSessionIdAtom) }),
  "session.activate-new": activateNew,
  ...layoutHandlers,
  ...browserHandlers,
  ...keymapHandlers,
  ...appearanceHandlers,
  ...notificationHandlers,
  ...scratchpadHandlers,
  ...internalHandlers,
  "ui.action": runUiAction,
};
