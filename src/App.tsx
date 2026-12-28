import { useEffect, Component, type ReactNode } from "react";
import { useAtomValue, useSetAtom, useStore } from "jotai";
import { Workspace } from "./components/layout/Workspace";
import { NoticeStack } from "./components/notices/NoticeStack";
import { HooksSetupDialog } from "./components/setup/HooksSetupDialog";
import { setupAgentListeners } from "./stores/agent";
import { setupHookListeners } from "./stores/hooks";
import { setupObsidianListeners } from "./stores/obsidian";
import { setupClickUpListeners } from "./stores/clickup";
import { setupLinearListeners } from "./stores/linear";
import { setupCrossSessionListeners } from "./stores/crossSession";
import {
  configAtom,
  configBaselineAtom,
  configLoadedAtom,
  configRevAtom,
  settingsOpenAtom,
  settingsSectionRequestAtom,
} from "./stores/config";
import "./stores/textScaleVariable";
import { applyConfigUpdate, shouldApplyRev, type ConfigUpdate } from "./lib/configMerge";
import { setupCtlBridge } from "./lib/ctl/bridge";
import { setupAgentActivityListeners } from "./stores/agentActivity";
import { setupWorktreeIncludeListener } from "./stores/worktreeInclude";
import { toastsAtom } from "./stores/toast";
import { announceCodexUpdate } from "./lib/codexUpdateNotice";
import { droppedKeymapOverridesAtom } from "./stores/keymapMigration";
import { shortcutRegistryAtom } from "./stores/shortcuts";
import { migrateKeymapOverrides } from "./lib/keymapMigration";
import { initKeyboardLayoutLabels } from "./lib/keymap";
import { invoke, listen } from "./lib/tauri";
import { dispatchDeepLink } from "./lib/deepLinkRouter";
import { hasPendingDeletes } from "./stores/pendingDeletes";
import { hasPendingLayoutSave, startLayoutPersistence } from "./stores/layoutPersistence";
import { flushBeforeExit } from "./lib/flushBeforeExit";
import { listenBeforeRestart } from "./lib/restartListener";
import { hasPendingFileWork } from "./stores/fileAutosave";
import { hasPendingNoteWork } from "./stores/scratchpad";
import { hasPendingDocWork } from "./stores/savedDocs";
import { announceRecoveredFiles } from "./stores/fileRecovery";
import { applyTheme, extractPaletteFromComputedStyle } from "./lib/themes";
import type { ThemePalette } from "./lib/types";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Trailing-edge debounce so rapid theme clicks collapse to a single backend
// invocation. 150ms balances perceived responsiveness against thrashing pi's
// hot-reloader / opencode's HTTP API when the user clicks through swatches.
// Fire the launch update-check once per process — StrictMode double-mounts
// effects in dev, and we don't want two GitHub round-trips / two toasts.
let updateCheckDone = false;
let recoveryAnnounced = false;

let themeSyncTimer: number | null = null;
function debouncedSyncPaletteToAgents(palette: ThemePalette): void {
  if (themeSyncTimer !== null) window.clearTimeout(themeSyncTimer);
  themeSyncTimer = window.setTimeout(() => {
    themeSyncTimer = null;
    invoke("apply_theme_to_agents", { palette }).catch((err) => {
      console.warn("[app] apply_theme_to_agents failed:", err);
    });
  }, 150);
}

class ErrorBoundary extends Component<
  { children: ReactNode },
  { error: Error | null }
> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <div className="flex h-full flex-col items-center justify-center gap-4 bg-background p-8">
          <p className="text-sm font-medium text-destructive">Something went wrong</p>
          <pre className="max-w-lg overflow-auto rounded-lg bg-card p-4 text-xs text-muted-foreground">
            {this.state.error.message}
          </pre>
          <button
            onClick={() => this.setState({ error: null })}
            className="rounded-md bg-secondary px-3 py-1.5 text-xs text-foreground hover:bg-secondary/80 transition-colors"
          >
            Try again
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

export function App() {
  const store = useStore();
  const setConfig = useSetAtom(configAtom);
  const setToasts = useSetAtom(toastsAtom);
  const config = useAtomValue(configAtom);
  const themeMode = config.theme_mode;
  const customThemes = config.custom_themes;

  useEffect(() => {
    getCurrentWindow().show().catch(() => {});
    // Cosmetic layout probe for key labels (Ñ vs ;) — no-op on WebKitGTK.
    void initKeyboardLayoutLabels();
  }, []);

  useEffect(() => startLayoutPersistence(), []);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listenBeforeRestart()
      .then((u) => {
        if (disposed) u();
        else unlisten = u;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Flush in-flight grace-window deletions before the window closes, so a
  // close inside the 7s undo window still finalizes the delete + cleanup
  // (BUG-28). A close inside the 500ms layout debounce would lose the layout,
  // so that save is flushed too. The race caps the wait so a stuck backend
  // delete or save can't wedge the close.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    let flushStarted = false;
    let raceSettled = false;
    getCurrentWindow()
      .onCloseRequested(async (event) => {
        // Pending state may never clear after the 5s race beats a stuck save,
        // so the fallback close() must pass without another race. Until the
        // race settles, a repeated close stays blocked so it cannot destroy
        // the window mid-save.
        if (flushStarted) {
          if (!raceSettled) event.preventDefault();
          return;
        }
        const pending =
          hasPendingDeletes() ||
          hasPendingLayoutSave() ||
          hasPendingFileWork() ||
          hasPendingNoteWork() ||
          hasPendingDocWork();
        if (!pending) return;
        flushStarted = true;
        event.preventDefault();
        await flushBeforeExit();
        raceSettled = true;
        // destroy() force-closes (needs allow-destroy); if it ever fails, the
        // fallback close() re-enters the handler and passes through via
        // raceSettled — never leave the window stuck open.
        try {
          await getCurrentWindow().destroy();
        } catch {
          await getCurrentWindow().close();
        }
      })
      .then((u) => {
        if (disposed) u();
        else unlisten = u;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const apply = (update: ConfigUpdate): boolean => {
      const before = store.get(configRevAtom);
      if (!shouldApplyRev(before, update.rev)) return false;
      const next = applyConfigUpdate(
        {
          config: store.get(configAtom),
          baseline: store.get(configBaselineAtom),
          rev: before,
          loaded: store.get(configLoadedAtom),
        },
        update,
      );
      store.set(configAtom, next.config);
      store.set(configBaselineAtom, next.baseline);
      store.set(configRevAtom, next.rev);
      store.set(configLoadedAtom, next.loaded);
      return true;
    };
    // The listener attaches before the snapshot is requested so a write landing
    // in between is never lost; the rev gate drops whichever of the two is older.
    listen<ConfigUpdate>("config:changed", (update) => {
      apply(update);
    })
      .then((u) => {
        if (disposed) {
          u();
          return;
        }
        unlisten = u;
        return invoke<ConfigUpdate>("get_config_snapshot", {}).then((snapshot) => {
          if (disposed) return;
          apply(snapshot);
          // One-pass keymap_overrides cleanup after the restructure: drop
          // overrides for removed ids and overrides that now collide with a
          // NEW default binding on a different id. Idempotent — an
          // already-clean config produces zero drops and this is a no-op.
          const { cleaned, dropped } = migrateKeymapOverrides(
            store.get(configBaselineAtom).keymap_overrides ?? {},
            store.get(shortcutRegistryAtom),
          );
          if (dropped.length === 0) return;
          setConfig((prev) => ({ ...prev, keymap_overrides: cleaned }));
          store.set(configBaselineAtom, (prev) => ({ ...prev, keymap_overrides: cleaned }));
          invoke("save_config", { config: { keymap_overrides: cleaned } }).catch(() => {});
          store.set(droppedKeymapOverridesAtom, dropped);
          setToasts({
            message: "Keyboard overrides reset",
            description: `${dropped.length} keymap override${dropped.length === 1 ? "" : "s"} reset by the shortcuts restructure — details in Settings → Keymap.`,
            type: "info",
            action: {
              label: "Open Keymap",
              onClick: () => {
                store.set(settingsSectionRequestAtom, "keymap");
                store.set(settingsOpenAtom, true);
              },
            },
          });
        });
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [setConfig, setToasts, store]);

  useEffect(() => {
    if (recoveryAnnounced) return;
    recoveryAnnounced = true;
    void announceRecoveredFiles();
  }, []);

  // Surface a published release as a toast on launch so users on an older
  // build discover it without opening Settings. Reuses the updater check;
  // silent on failure (offline / GitHub rate-limit) — it's best-effort.
  useEffect(() => {
    if (updateCheckDone) return;
    updateCheckDone = true;
    void announceCodexUpdate(setToasts);
    invoke<{ hasUpdate: boolean; latestVersion: string }>("check_app_update")
      .then((r) => {
        if (!r.hasUpdate) return;
        setToasts({
          message: "Update available",
          description: `Nergal v${r.latestVersion} is out.`,
          type: "info",
          action: {
            label: "Open About",
            onClick: () => {
              store.set(settingsSectionRequestAtom, "about");
              store.set(settingsOpenAtom, true);
            },
          },
        });
      })
      .catch(() => {});
  }, [setToasts, store]);

  useEffect(() => {
    applyTheme(themeMode, customThemes);
    const handle = requestAnimationFrame(() => {
      const palette = extractPaletteFromComputedStyle();
      debouncedSyncPaletteToAgents(palette);
    });
    return () => cancelAnimationFrame(handle);
  }, [themeMode, customThemes]);

  useEffect(() => {
    document.documentElement.dataset.panelGlow = config.panel_glow ? "on" : "off";
  }, [config.panel_glow]);

  useEffect(() => {
    const unlisteners = setupHookListeners(store);
    const unlistenAgents = setupAgentListeners();
    const unlistenObsidian = setupObsidianListeners(store);
    const unlistenClickUp = setupClickUpListeners(store);
    const unlistenLinear = setupLinearListeners(store);
    const unlistenCrossSession = setupCrossSessionListeners(store);
    const unlistenCtl = setupCtlBridge(store);
    const unlistenAgentActivity = setupAgentActivityListeners(store);
    const unlistenWorktreeInclude = setupWorktreeIncludeListener(store);
    const unlistenDeepLink = listen<string>("deeplink:received", (url) => {
      dispatchDeepLink(url);
    });
    invoke<string[]>("drain_pending_deeplinks")
      .then((urls) => urls.forEach(dispatchDeepLink))
      .catch((err) => console.warn("[deeplink] drain failed:", err));
    return () => {
      unlisteners.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenAgents.then((fn) => fn());
      unlistenObsidian.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenClickUp.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenLinear.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenCrossSession.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenCtl.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenWorktreeInclude.then((fn) => fn());
      unlistenAgentActivity.then((fns) => {
        for (const fn of fns) fn();
      });
      unlistenDeepLink.then((fn) => fn());
    };
  }, [store]);

  return (
    <ErrorBoundary>
      <Workspace />
      <NoticeStack />
      <HooksSetupDialog />
    </ErrorBoundary>
  );
}
