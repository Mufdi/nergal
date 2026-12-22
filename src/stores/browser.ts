import { atom } from "jotai";
import { invoke } from "@/lib/tauri";
import { activeSessionIdAtom } from "./workspace";
import { FALLBACK_NOTICE } from "@/lib/browser/notices";
import { onSessionPruned, sessionScopedMapAtom } from "./sessionScope";

export type BrowserMode = "dock" | "floating";
export type BrowserColorScheme = "light" | "dark";

export interface BrowserTab {
  id: string;
  url: string;
  back: string[];
  forward: string[];
  /// Bumped to force iframe re-fetch (key prop).
  reloadKey: number;
  /// Bumped on hard-reload to append a `?_cb=<n>` query param. Forces a
  /// fresh fetch bypassing any HTTP cache the embedded WebKit holds —
  /// matches Ctrl+Shift+R semantics in real browsers. Soft reload keeps
  /// this stable so it doesn't pollute the URL on every F5.
  cacheBust: number;
  /// Best-effort label derived from URL hostname or last path segment.
  label: string;
  render?: "webview" | "iframe";
  canBack?: boolean;
  canForward?: boolean;
  title?: string;
  loading?: boolean;
}

export interface BrowserPageEvent {
  tab_id: string;
  url: string;
  title?: string | null;
  loading?: boolean;
  can_back: boolean;
  can_forward?: boolean;
}

export interface BrowserSessionState {
  tabs: BrowserTab[];
  activeTabId: string | null;
  mode: BrowserMode;
  colorScheme: BrowserColorScheme;
}

const DEFAULT_URL = "about:blank";
const BLANK_URLS = new Set(["", DEFAULT_URL]);

export function isBlankUrl(url: string): boolean {
  return BLANK_URLS.has(url);
}

function emptyState(): BrowserSessionState {
  // Default `dark` matches nergal's chrome aesthetic. Sites that respect
  // `prefers-color-scheme: dark` will render dark; light-only sites stay
  // light. User can flip via the Sun/Moon toolbar button.
  return { tabs: [], activeTabId: null, mode: "dock", colorScheme: "dark" };
}

function makeTabId(): string {
  return `bt-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function deriveLabel(url: string): string {
  if (!url || url === DEFAULT_URL) return "New tab";
  try {
    const u = new URL(url);
    if (u.hostname === "localhost" || u.hostname === "127.0.0.1") {
      return u.port ? `:${u.port}` : "localhost";
    }
    return u.hostname.replace(/^www\./, "");
  } catch {
    return url.slice(0, 24);
  }
}

export const browserSessionsAtom = sessionScopedMapAtom<BrowserSessionState>();

export const browserSessionForActiveAtom = atom<BrowserSessionState>((get) => {
  const sid = get(activeSessionIdAtom);
  if (!sid) return emptyState();
  return get(browserSessionsAtom)[sid] ?? emptyState();
});

export const browserActiveTabAtom = atom<BrowserTab | null>((get) => {
  const state = get(browserSessionForActiveAtom);
  if (!state.activeTabId) return null;
  return state.tabs.find((t) => t.id === state.activeTabId) ?? null;
});

export const browserModeForSessionAtom = atom<BrowserMode>((get) => {
  return get(browserSessionForActiveAtom).mode;
});

export const browserColorSchemeForSessionAtom = atom<BrowserColorScheme>((get) => {
  return get(browserSessionForActiveAtom).colorScheme;
});

/// Globally detected localhost dev-server ports (emitted by the Rust scanner).
/// Not per-session.
export const localhostPortsAtom = atom<number[]>([]);

/// `null` until the backend answers the render-path probe.
export const browserWebviewSupportedAtom = atom<boolean | null>(null);

/// Count of page views currently shown; the toaster moves aside while it is above zero.
export const browserChildVisibleAtom = atom(0);

export const browserNoticeAtom = atom<string | null>(null);

/// Port of the app's own dev server (dev builds only); pages never navigate to it.
export const browserAppPortAtom = atom<number | null>(null);

function fire(command: string, args: Record<string, unknown>): void {
  Promise.resolve(invoke(command, args)).catch(() => {});
}

/// Open-state of the status-bar ports popover, lifted out of the component so a
/// global shortcut can toggle it (and keyboard-nav/kill from there).
export const portsPopoverOpenAtom = atom(false);

/// Bounding box (viewport coords) of the active browser slot. Used by
/// `BrowserHost` to position itself fixed-overlay so the iframe never
/// DOM-moves between parents (which would force a reload per HTML spec).
export interface BrowserSlotBbox {
  x: number;
  y: number;
  w: number;
  h: number;
}

function updateSession(
  prev: Record<string, BrowserSessionState>,
  sid: string,
  updater: (s: BrowserSessionState) => BrowserSessionState,
): Record<string, BrowserSessionState> {
  const current = prev[sid] ?? emptyState();
  return { ...prev, [sid]: updater(current) };
}

function updateTab(
  state: BrowserSessionState,
  tabId: string,
  updater: (t: BrowserTab) => BrowserTab,
): BrowserSessionState {
  return {
    ...state,
    tabs: state.tabs.map((t) => (t.id === tabId ? updater(t) : t)),
  };
}

function isWebviewTab(
  sessions: Record<string, BrowserSessionState>,
  params: { sessionId: string; tabId: string },
): boolean {
  return sessions[params.sessionId]?.tabs.find((t) => t.id === params.tabId)?.render === "webview";
}

/// Open a new internal tab (and create the panel state if first). If a tab
/// with the same URL already exists AND it isn't the placeholder
/// `about:blank`, focus it instead of duplicating. about:blank tabs are
/// always created fresh — the user clicked `+` for a reason.
export const browserNewTabAction = atom(
  null,
  async (_get, set, params: { sessionId: string; url?: string }) => {
    const initialUrl = params.url ?? DEFAULT_URL;
    const validatedUrl =
      initialUrl === DEFAULT_URL
        ? DEFAULT_URL
        : await invoke<string>("browser_validate_url", { url: initialUrl });
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => {
        if (validatedUrl !== DEFAULT_URL) {
          const existing = state.tabs.find((t) => t.url === validatedUrl);
          if (existing) {
            return { ...state, activeTabId: existing.id };
          }
        }
        const newTab: BrowserTab = {
          id: makeTabId(),
          url: validatedUrl,
          back: [],
          forward: [],
          reloadKey: 0,
          cacheBust: 0,
          label: deriveLabel(validatedUrl),
        };
        return {
          ...state,
          tabs: [...state.tabs, newTab],
          activeTabId: newTab.id,
        };
      });
    });
  },
);

// Synchronous so the caller gets the id back before the next mirror push; the backend validates the URL again before it loads.
function agentTabUrl(url: string): string {
  const parsed = new URL(url);
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new Error("invalid_args");
  }
  return url;
}

export const browserAgentOpenTabAction = atom(
  null,
  (_get, set, params: { sessionId: string; url: string }): string => {
    const url = agentTabUrl(params.url);
    const newTab: BrowserTab = {
      id: makeTabId(),
      url,
      back: [],
      forward: [],
      reloadKey: 0,
      cacheBust: 0,
      label: deriveLabel(url),
    };
    set(browserSessionsAtom, (prev) =>
      updateSession(prev, params.sessionId, (state) => ({
        ...state,
        tabs: [...state.tabs, newTab],
        activeTabId: state.activeTabId ?? newTab.id,
      })),
    );
    return newTab.id;
  },
);

export const browserCloseTabAction = atom(
  null,
  (get, set, params: { sessionId: string; tabId: string }) => {
    const closing = get(browserSessionsAtom)[params.sessionId]?.tabs.find((t) => t.id === params.tabId);
    if (closing && closing.render !== "iframe") {
      fire("browser_webview_close", { tabId: params.tabId });
    }
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => {
        const idx = state.tabs.findIndex((t) => t.id === params.tabId);
        if (idx < 0) return state;
        const remaining = state.tabs.filter((t) => t.id !== params.tabId);
        let nextActive = state.activeTabId;
        if (state.activeTabId === params.tabId) {
          // Activate the next-best tab: the one to the right, else to the left.
          const fallback = remaining[idx] ?? remaining[idx - 1] ?? null;
          nextActive = fallback?.id ?? null;
        }
        return { ...state, tabs: remaining, activeTabId: nextActive };
      });
    });
  },
);

export const browserActivateTabAction = atom(
  null,
  (_get, set, params: { sessionId: string; tabId: string }) => {
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => ({
        ...state,
        activeTabId: params.tabId,
      }));
    });
  },
);

/// Validate via backend then commit the navigation to the active tab (or a
/// specific tabId). Pushes the previous URL to history.back, clears
/// history.forward. A page view reports its own URL through `browser:page-event`, so writing
/// it here would race a fast redirect and put the typed URL back in the bar.
export const browserNavigateAction = atom(
  null,
  async (
    get,
    set,
    params: { sessionId: string; url: string; tabId?: string },
  ) => {
    const validated = await invoke<string>("browser_validate_url", {
      url: params.url,
    });
    const state = get(browserSessionsAtom)[params.sessionId];
    const targetId = params.tabId ?? state?.activeTabId;
    const target = state?.tabs.find((t) => t.id === targetId);
    // A blank tab owns no page view (the sync closes it), so the committed URL is what opens a new one.
    if (target?.render === "webview" && !isBlankUrl(target.url)) {
      await invoke("browser_webview_navigate", { tabId: targetId, url: validated });
      return;
    }
    set(browserSessionsAtom, (prev) => {
      const state = prev[params.sessionId] ?? emptyState();
      const tabId = params.tabId ?? state.activeTabId;
      if (!tabId) return prev;
      return updateSession(prev, params.sessionId, (s) =>
        updateTab(s, tabId, (t) => {
          const back =
            t.url && t.url !== DEFAULT_URL && t.url !== validated
              ? [...t.back, t.url]
              : t.back;
          return {
            ...t,
            url: validated,
            back,
            forward: [],
            label: deriveLabel(validated),
          };
        }),
      );
    });
  },
);

export const browserGoBackAction = atom(
  null,
  (get, set, params: { sessionId: string; tabId: string }) => {
    if (isWebviewTab(get(browserSessionsAtom), params)) {
      fire("browser_webview_history", { tabId: params.tabId, action: "back" });
      return;
    }
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, params.tabId, (t) => {
          const target = t.back[t.back.length - 1];
          if (!target) return t;
          return {
            ...t,
            url: target,
            back: t.back.slice(0, -1),
            forward: [...t.forward, t.url],
            label: deriveLabel(target),
          };
        }),
      );
    });
  },
);

export const browserGoForwardAction = atom(
  null,
  (get, set, params: { sessionId: string; tabId: string }) => {
    if (isWebviewTab(get(browserSessionsAtom), params)) {
      fire("browser_webview_history", { tabId: params.tabId, action: "forward" });
      return;
    }
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, params.tabId, (t) => {
          const target = t.forward[t.forward.length - 1];
          if (!target) return t;
          return {
            ...t,
            url: target,
            back: [...t.back, t.url],
            forward: t.forward.slice(0, -1),
            label: deriveLabel(target),
          };
        }),
      );
    });
  },
);

export const browserReloadAction = atom(
  null,
  (get, set, params: { sessionId: string; tabId: string }) => {
    if (isWebviewTab(get(browserSessionsAtom), params)) {
      fire("browser_webview_history", { tabId: params.tabId, action: "reload" });
      return;
    }
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, params.tabId, (t) => ({
          ...t,
          reloadKey: t.reloadKey + 1,
        })),
      );
    });
  },
);

/// Hard reload: bumps `reloadKey` AND `cacheBust` so the iframe `src`
/// gains a fresh `?_cb=<n>` query param, forcing the embedded WebKit to
/// fetch from origin instead of serving from cache. Matches the semantics
/// of Ctrl+Shift+R in real browsers.
export const browserHardReloadAction = atom(
  null,
  (get, set, params: { sessionId: string; tabId: string }) => {
    if (isWebviewTab(get(browserSessionsAtom), params)) {
      fire("browser_webview_history", { tabId: params.tabId, action: "hard_reload" });
      return;
    }
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, params.tabId, (t) => ({
          ...t,
          reloadKey: t.reloadKey + 1,
          cacheBust: t.cacheBust + 1,
        })),
      );
    });
  },
);

export const browserSetModeAction = atom(
  null,
  (_get, set, params: { sessionId: string; mode: BrowserMode }) => {
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => ({
        ...state,
        mode: params.mode,
      }));
    });
  },
);

export const browserToggleModeAction = atom(
  null,
  (_get, set, sessionId: string) => {
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, sessionId, (state) => ({
        ...state,
        mode: state.mode === "dock" ? "floating" : "dock",
      }));
    });
  },
);

/// Cycle the active internal tab forward (+1) or backward (-1). Used by
/// Ctrl+Tab / Ctrl+Shift+Tab when focus is inside the browser panel.
export const browserCycleTabAction = atom(
  null,
  (_get, set, params: { sessionId: string; direction: 1 | -1 }) => {
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => {
        if (state.tabs.length <= 1) return state;
        const idx = state.tabs.findIndex((t) => t.id === state.activeTabId);
        if (idx < 0) return { ...state, activeTabId: state.tabs[0]?.id ?? null };
        const nextIdx =
          (idx + params.direction + state.tabs.length) % state.tabs.length;
        return { ...state, activeTabId: state.tabs[nextIdx].id };
      });
    });
  },
);

export const browserSetColorSchemeAction = atom(
  null,
  (_get, set, params: { sessionId: string; scheme: BrowserColorScheme }) => {
    set(browserSessionsAtom, (prev) => {
      return updateSession(prev, params.sessionId, (state) => ({
        ...state,
        colorScheme: params.scheme,
      }));
    });
  },
);

export const browserPageEventAction = atom(
  null,
  (_get, set, params: { sessionId: string; event: BrowserPageEvent }) => {
    const { event } = params;
    set(browserSessionsAtom, (prev) => {
      if (!prev[params.sessionId]) return prev;
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, event.tab_id, (t) => ({
          ...t,
          url: event.url,
          label: deriveLabel(event.url),
          canBack: event.can_back,
          canForward: event.can_forward ?? t.canForward,
          title: event.title ?? t.title,
          loading: event.loading ?? t.loading,
        })),
      );
    });
  },
);

export const browserSetRenderAction = atom(
  null,
  (_get, set, params: { sessionId: string; tabId: string; render: "webview" | "iframe" }) => {
    set(browserSessionsAtom, (prev) => {
      if (!prev[params.sessionId]) return prev;
      return updateSession(prev, params.sessionId, (state) =>
        updateTab(state, params.tabId, (t) => ({ ...t, render: params.render })),
      );
    });
  },
);

export const browserMarkIframeFallbackAction = atom(
  null,
  (_get, set, params: { sessionId: string; tabId: string }) => {
    set(browserSetRenderAction, { ...params, render: "iframe" });
    set(browserNoticeAtom, FALLBACK_NOTICE);
  },
);

onSessionPruned((sessionId) => {
  fire("browser_webview_close_session", { sessionId });
});
