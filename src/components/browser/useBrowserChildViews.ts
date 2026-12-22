import { startBrowserAgentBridge } from "@/stores/browserAgent";
import { useEffect, useMemo, useRef } from "react";
import { useAtomValue, useStore } from "jotai";
import { invoke, subscribe } from "@/lib/tauri";
import { activeSessionIdAtom } from "@/stores/workspace";
import { keymapOverridesAtom, resolvedShortcutsAtom } from "@/stores/shortcuts";
import {
  browserAppPortAtom,
  browserChildVisibleAtom,
  browserCloseTabAction,
  browserCycleTabAction,
  browserHardReloadAction,
  browserMarkIframeFallbackAction,
  browserNewTabAction,
  browserNoticeAtom,
  browserPageEventAction,
  browserReloadAction,
  browserSessionsAtom,
  browserSetRenderAction,
  browserToggleModeAction,
  browserWebviewSupportedAtom,
  type BrowserPageEvent,
  isBlankUrl,
} from "@/stores/browser";
import { LOCKED_SHORTCUT_IDS } from "@/lib/keymap";
import { computeChildState, pickSlotRect, SLOT_ATTR, type Rect } from "@/lib/browser/childState";
import { nextChildSeq } from "@/lib/browser/childSeq";
import {
  blockingOverlays,
  OVERLAY_SELECTORS,
  type OverlayCandidate,
} from "@/lib/browser/overlayBlock";
import { shouldReleasePageFocus } from "@/lib/browser/focusRelease";
import { releaseBrowserPageFocus } from "@/lib/browser/releaseFocus";
import { focusZoneAtom } from "@/stores/shortcuts";
import { staleChildren } from "@/lib/browser/staleChildren";
import { pageFocusTiming } from "@/lib/browser/pageFocus";
import { startOverlayWatch, stepOverlayWatch, type OverlayWatch } from "@/lib/browser/overlayHold";
import {
  clearLeaderOrigin,
  noteLeaderStartedFromPage,
  refocusAfterLeaderAbort,
} from "@/lib/browser/leaderRefocus";
import {
  DOWNLOAD_NOTICE,
  interceptRejectionNotice,
  isPolicyDenied,
  policyDeniedNotice,
} from "@/lib/browser/notices";
import { leaderPendingAtom, onLeaderAborted } from "@/stores/leader";
import { effectiveRender } from "@/lib/browser/renderBackend";
import {
  browserChildKeyAction,
  buildIntercepts,
  chordKeys,
  replayTarget,
  type InterceptChord,
  type ChildKeyPayload,
} from "@/lib/browser/keyIntercepts";

type Store = ReturnType<typeof useStore>;
type OpenOutcome = "created" | "already_exists" | "superseded";

interface ChildRecord {
  sessionId: string;
  lastKey: string;
  lastRect: Rect;
  busy: boolean;
}

const ZERO_RECT: Rect = { x: 0, y: 0, w: 0, h: 0 };
const OVERLAY_QUERY = OVERLAY_SELECTORS.join(",");

// Module scope: the page views live in the backend for the whole app run, so a remount of the
// host must neither reopen them nor forget which ones exist.
const children = new Map<string, ChildRecord>();
let startup: Promise<boolean> | null = null;
let pendingFocusTab: string | null = null;
let overlayWatch: OverlayWatch | null = null;
let overlayChords: InterceptChord[] = [];

export function getPendingFocusTab(): string | null {
  return pendingFocusTab;
}

export function resetChildViewsForTest(): void {
  children.clear();
  pendingFocusTab = null;
  overlayWatch = null;
  overlayChords = [];
}

function focusPage(tabId: string): void {
  Promise.resolve(invoke("browser_webview_focus", { tabId })).catch(() => {});
}

export function requestPageFocus(tabId: string): void {
  if (pageFocusTiming(children.get(tabId)) === "now") {
    focusPage(tabId);
    return;
  }
  pendingFocusTab = tabId;
}

function startChildViews(store: Store): Promise<boolean> {
  startup ??= (async () => {
    const supported = await invoke<boolean>("browser_webview_supported").catch(() => false);
    store.set(browserWebviewSupportedAtom, supported);
    if (!supported) return false;
    await invoke("browser_webview_close_all").catch(() => {});
    const port = await invoke<number | null>("browser_webview_app_port").catch(() => null);
    store.set(browserAppPortAtom, port ?? null);
    return true;
  })();
  return startup;
}

function rounded(rect: Rect): Rect {
  return { x: Math.round(rect.x), y: Math.round(rect.y), w: Math.round(rect.w), h: Math.round(rect.h) };
}

function stateKey(visible: boolean, overlay: boolean, rect: Rect): string {
  return `${visible}|${overlay}|${rect.x},${rect.y},${rect.w},${rect.h}`;
}

function sessionOfTab(store: Store, tabId: string): string | null {
  for (const [sessionId, state] of Object.entries(store.get(browserSessionsAtom))) {
    if (state.tabs.some((t) => t.id === tabId)) return sessionId;
  }
  return null;
}

function focusIfPending(tabId: string, visible: boolean): void {
  if (!visible || pendingFocusTab !== tabId) return;
  pendingFocusTab = null;
  focusPage(tabId);
}

function overlayCandidates(elements: Element[], slotEl: Element | null): OverlayCandidate[] {
  const out: OverlayCandidate[] = [];
  for (const el of elements) {
    if (!el.isConnected) continue;
    const r = el.getBoundingClientRect();
    out.push({
      selector: OVERLAY_SELECTORS.find((sel) => el.matches(sel)) ?? OVERLAY_QUERY,
      rect: { x: r.x, y: r.y, w: r.width, h: r.height },
      insideSlot: slotEl?.contains(el) ?? false,
      floatingPanelId:
        el.closest("[data-floating-panel-id]")?.getAttribute("data-floating-panel-id") ?? null,
    });
  }
  return out;
}

function openChild(
  store: Store,
  sessionId: string,
  tabId: string,
  url: string,
  rect: Rect,
  key: string,
): void {
  const record: ChildRecord = { sessionId, lastKey: key, lastRect: rect, busy: true };
  children.set(tabId, record);
  invoke<OpenOutcome>("browser_webview_open", {
    sessionId,
    tabId,
    url,
    rect,
    visible: true,
    seq: nextChildSeq(tabId),
  })
    .then((outcome) => {
      record.busy = false;
      if (outcome === "superseded") {
        children.delete(tabId);
        return;
      }
      store.set(browserSetRenderAction, { sessionId, tabId, render: "webview" });
      focusIfPending(tabId, true);
    })
    .catch((err) => {
      children.delete(tabId);
      if (isPolicyDenied(err)) {
        store.set(browserCloseTabAction, { sessionId, tabId });
        store.set(browserNoticeAtom, policyDeniedNotice(err));
        return;
      }
      store.set(browserMarkIframeFallbackAction, { sessionId, tabId });
    });
}

function pushState(tabId: string, visible: boolean, overlay: boolean, rect: Rect): void {
  Promise.resolve(
    invoke("browser_webview_set_state", { tabId, rect, visible, overlay, seq: nextChildSeq(tabId) }),
  )
    .then(() => focusIfPending(tabId, visible))
    .catch(() => {});
}

function syncChildren(store: Store, panelShown: boolean, overlayEls: Element[]): void {
  const sessions = store.get(browserSessionsAtom);
  const activeSessionId = store.get(activeSessionIdAtom);
  const supported = store.get(browserWebviewSupportedAtom);
  const slotEls = Array.from(document.querySelectorAll(`[${SLOT_ATTR}]`));
  const slot = pickSlotRect(slotEls);
  const blocking = slot ? blockingOverlays(overlayCandidates(overlayEls, slotEls[0] ?? null), slot) : [];
  const overlayRects = blocking.map((c) => c.rect);
  const appWindow = { w: window.innerWidth, h: window.innerHeight };
  const activeTabId = activeSessionId ? sessions[activeSessionId]?.activeTabId : null;
  if (pendingFocusTab && pendingFocusTab !== activeTabId) pendingFocusTab = null;

  const known = new Set<string>();
  const existing = new Set<string>();
  let visibleCount = 0;
  for (const [sessionId, state] of Object.entries(sessions)) {
    for (const tab of state.tabs) {
      existing.add(tab.id);
      if (isBlankUrl(tab.url) || effectiveRender(tab.render, supported) !== "webview") continue;
      known.add(tab.id);
      const input = {
        panelShown,
        isActiveTab: state.activeTabId === tab.id,
        isActiveSession: sessionId === activeSessionId,
        slot,
        overlayRects,
        appWindow,
      };
      const next = computeChildState(input);
      const overlay = !next.visible && computeChildState({ ...input, overlayRects: [] }).visible;
      const record = children.get(tab.id);
      const rect = rounded(next.rect ?? record?.lastRect ?? ZERO_RECT);
      const key = stateKey(next.visible, overlay, rect);
      if (!record) {
        if (next.visible) openChild(store, sessionId, tab.id, tab.url, rect, key);
        continue;
      }
      if (record.busy) continue;
      if (next.visible) visibleCount += 1;
      if (key === record.lastKey) continue;
      record.lastKey = key;
      if (next.rect) record.lastRect = rect;
      pushState(tab.id, next.visible, overlay, rect);
    }
  }
  if (overlayWatch) {
    const tabId = overlayWatch.tabId;
    const watched = children.get(tabId);
    const step = stepOverlayWatch(overlayWatch, !!watched && watched.lastKey.startsWith("true|"));
    overlayWatch = watched ? step.watch : null;
    if (step.release) {
      Promise.resolve(invoke("browser_webview_release_focus", { tabId })).catch(() => {});
    }
  }
  const stale = staleChildren(children.keys(), known, existing);
  for (const tabId of stale.close) {
    Promise.resolve(invoke("browser_webview_close", { tabId })).catch(() => {});
  }
  for (const tabId of [...stale.close, ...stale.drop]) children.delete(tabId);
  if (store.get(browserChildVisibleAtom) !== visibleCount) {
    store.set(browserChildVisibleAtom, visibleCount);
  }
}

function hideAll(): void {
  for (const [tabId, record] of children) {
    if (record.busy) continue;
    record.lastKey = "hidden-by-unmount";
    pushState(tabId, false, false, record.lastRect);
  }
}

function replay(payload: ChildKeyPayload): void {
  replayTarget().dispatchEvent(
    new KeyboardEvent("keydown", {
      code: payload.code,
      key: payload.key,
      ctrlKey: payload.ctrl,
      shiftKey: payload.shift,
      altKey: payload.alt,
      metaKey: payload.meta,
      bubbles: true,
      cancelable: true,
    }),
  );
}

function activeWebviewTab(store: Store, sessionId: string): string | null {
  const state = store.get(browserSessionsAtom)[sessionId];
  const tab = state?.tabs.find((t) => t.id === state.activeTabId);
  return tab?.render === "webview" ? tab.id : null;
}

function isOverlayChord(payload: ChildKeyPayload): boolean {
  return overlayChords.some(
    (c) =>
      c.kind === "overlay" &&
      c.code === payload.code &&
      c.ctrl === payload.ctrl &&
      c.shift === payload.shift &&
      c.alt === payload.alt,
  );
}

export function handleChildKey(store: Store, payload: ChildKeyPayload): void {
  const keys = chordKeys(payload);
  const action = keys ? browserChildKeyAction(keys) : "replay";
  const sessionId = store.get(activeSessionIdAtom);
  if (action === "replay") {
    const wasPending = store.get(leaderPendingAtom) !== null;
    replay(payload);
    const pageTab = sessionId ? activeWebviewTab(store, sessionId) : null;
    if (!wasPending && store.get(leaderPendingAtom) !== null) {
      noteLeaderStartedFromPage(pageTab);
    } else if (pageTab && isOverlayChord(payload)) {
      overlayWatch = startOverlayWatch(pageTab);
    }
    return;
  }
  if (!sessionId) return;
  const activeId = store.get(browserSessionsAtom)[sessionId]?.activeTabId ?? null;
  switch (action) {
    case "NewTab":
      void store.set(browserNewTabAction, { sessionId }).catch(() => {});
      return;
    case "CloseTab":
      if (activeId) store.set(browserCloseTabAction, { sessionId, tabId: activeId });
      pendingFocusTab = activeWebviewTab(store, sessionId);
      return;
    case "NextTab":
    case "PrevTab":
      store.set(browserCycleTabAction, { sessionId, direction: action === "NextTab" ? 1 : -1 });
      pendingFocusTab = activeWebviewTab(store, sessionId);
      return;
    case "Reload":
      if (activeId) store.set(browserReloadAction, { sessionId, tabId: activeId });
      return;
    case "HardReload":
      if (activeId) store.set(browserHardReloadAction, { sessionId, tabId: activeId });
      return;
    case "ToggleMode":
      store.set(browserToggleModeAction, sessionId);
      return;
  }
}

export function useBrowserChildViews(panelShown: boolean): void {
  const store = useStore();
  const shownRef = useRef(panelShown);
  shownRef.current = panelShown;
  const registry = useAtomValue(resolvedShortcutsAtom);
  const overrides = useAtomValue(keymapOverridesAtom);
  const effectiveOverrides = useMemo(
    () => Object.fromEntries(Object.entries(overrides).filter(([id]) => !LOCKED_SHORTCUT_IDS.has(id))),
    [overrides],
  );

  useEffect(() => {
    let raf = 0;
    let cancelled = false;
    let overlayEls: Element[] = [];
    const collect = () => {
      overlayEls = Array.from(document.querySelectorAll(OVERLAY_QUERY));
    };
    collect();
    const observer = new MutationObserver(collect);
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["role", "data-nergal-overlay"],
    });
    const tick = () => {
      syncChildren(store, shownRef.current, overlayEls);
      raf = requestAnimationFrame(tick);
    };
    void startChildViews(store).then((supported) => {
      if (supported && !cancelled) tick();
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      hideAll();
    };
  }, [store]);

  useEffect(() => {
    const chords = buildIntercepts(registry, effectiveOverrides);
    overlayChords = chords;
    let cancelled = false;
    void startChildViews(store).then((supported) => {
      if (!supported || cancelled) return;
      return invoke("browser_webview_set_key_intercepts", { chords }).catch((err) => {
        store.set(browserNoticeAtom, interceptRejectionNotice(err));
      });
    });
    return () => {
      cancelled = true;
    };
  }, [store, registry, effectiveOverrides]);

  useEffect(() => {
    let previous = store.get(focusZoneAtom);
    return store.sub(focusZoneAtom, () => {
      const next = store.get(focusZoneAtom);
      if (shouldReleasePageFocus(previous, next)) releaseBrowserPageFocus();
      previous = next;
    });
  }, [store]);

  useEffect(() => {
    const unsubscribeLeader = onLeaderAborted(() => refocusAfterLeaderAbort(requestPageFocus));
    const unsubscribePending = store.sub(leaderPendingAtom, () => {
      if (store.get(leaderPendingAtom) === null) clearLeaderOrigin();
    });
    const unsubscribeEvents = registerBrowserListeners(store);
    const unsubscribeAgent = startBrowserAgentBridge(store);
    return () => {
      unsubscribeLeader();
      unsubscribePending();
      unsubscribeEvents();
      unsubscribeAgent();
    };
  }, [store]);
}

export function registerBrowserListeners(store: Store): () => void {
  const unsubscribers = [
    subscribe<ChildKeyPayload>("browser:child-key", (payload) => handleChildKey(store, payload)),
    subscribe<BrowserPageEvent>("browser:page-event", (event) => {
      const sessionId = sessionOfTab(store, event.tab_id);
      if (sessionId) store.set(browserPageEventAction, { sessionId, event });
    }),
    subscribe<{ tab_id: string }>("browser:page-focus", ({ tab_id }) => {
      if (sessionOfTab(store, tab_id)) store.set(focusZoneAtom, "panel");
    }),
    subscribe<{ tab_id: string; url: string }>("browser:new-window", ({ tab_id, url }) => {
      const sessionId = sessionOfTab(store, tab_id);
      if (!sessionId) return;
      store.set(browserNewTabAction, { sessionId, url }).catch((err) => {
        store.set(browserNoticeAtom, `Could not open ${url} in a new tab: ${String(err)}`);
      });
    }),
    subscribe<{ tab_id: string; url: string }>("browser:download-blocked", () => {
      store.set(browserNoticeAtom, DOWNLOAD_NOTICE);
    }),
  ];
  return () => {
    for (const unsubscribe of unsubscribers) unsubscribe();
  };
}
