import { atom, type getDefaultStore } from "jotai";
import { invoke, listen } from "@/lib/tauri";
import type { ObsidianConfig, ResolvedObsidianConfig } from "@/lib/types";
import { activeWorkspaceAtom, sessionNameMapAtom, workspacesAtom } from "./workspace";
import {
  loadObsidianTemplates,
  obsidianTemplatesAtom,
  type ObsidianTemplate,
} from "./obsidianTemplates";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { toastsAtom } from "./toast";
import { loadWorkspaceDefaultPinsAtom, pinnedNotesMapAtom } from "./pinnedNotes";
import { liveSessionIdsAtom } from "./sessionColors";

export interface PinnedNoteChangedPayload {
  session_id: string;
  path: string;
}

export function noteName(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base.replace(/\.md$/i, "");
}

type Store = ReturnType<typeof getDefaultStore>;

export interface ObsidianConfigChangedPayload {
  workspace_id: string;
  config: ResolvedObsidianConfig;
}

export const obsidianDefaultConfig: ResolvedObsidianConfig = {
  vault_root: null,
  vault_name: null,
  quick_capture_path: null,
  templates_path: null,
  render_wikilinks: true,
  search_subdir: null,
  default_pinned_note_paths: [],
};

export const obsidianConfigAtom = atom<ResolvedObsidianConfig | null>(null);

// "subdir" is a no-op unless the active config has a non-empty search_subdir.
export const vaultSearchScopeAtom = atom<"whole" | "subdir">("whole");

export const obsidianEnabledAtom = atom((get) => {
  const cfg = get(obsidianConfigAtom);
  return cfg?.vault_root != null && cfg.vault_root !== "";
});

export const obsidianSelectedWorkspaceIdAtom = atom<string | null>(null);
export const obsidianSettingsResolvedAtom = atom<ResolvedObsidianConfig | null>(null);

export const obsidianDraftAtom = atom<ObsidianConfig>(obsidianDefaultConfig);
export const obsidianApplyBusyAtom = atom<boolean>(false);

export const obsidianDraftDirtyAtom = atom((get) => {
  const draft = get(obsidianDraftAtom);
  const resolved = get(obsidianSettingsResolvedAtom) ?? obsidianDefaultConfig;
  return (
    draft.vault_root !== resolved.vault_root ||
    draft.vault_name !== resolved.vault_name ||
    draft.quick_capture_path !== resolved.quick_capture_path ||
    draft.templates_path !== resolved.templates_path ||
    draft.render_wikilinks !== resolved.render_wikilinks ||
    draft.search_subdir !== resolved.search_subdir ||
    JSON.stringify(draft.default_pinned_note_paths ?? []) !==
      JSON.stringify(resolved.default_pinned_note_paths ?? [])
  );
});

export const resetObsidianDraftAtom = atom(null, (get, set) => {
  set(obsidianDraftAtom, get(obsidianSettingsResolvedAtom) ?? obsidianDefaultConfig);
});

export const loadObsidianConfigAtom = atom(null, async (get, set) => {
  const ws = get(activeWorkspaceAtom);
  if (!ws) {
    set(obsidianConfigAtom, obsidianDefaultConfig);
    return;
  }
  try {
    const cfg = await invoke<ResolvedObsidianConfig>("get_obsidian_config", {
      workspaceId: ws.id,
    });
    set(obsidianConfigAtom, cfg);
  } catch (err) {
    console.warn("[obsidian] get_obsidian_config failed:", err);
    set(obsidianConfigAtom, obsidianDefaultConfig);
  }
});

export const saveObsidianConfigAtom = atom(
  null,
  async (
    get,
    set,
    args: { workspaceId: string; cfg: ObsidianConfig },
  ): Promise<ResolvedObsidianConfig | null> => {
    try {
      const resolved = await invoke<ResolvedObsidianConfig>("save_obsidian_config", {
        workspaceId: args.workspaceId,
        cfg: args.cfg,
      });
      set(obsidianSettingsResolvedAtom, resolved);
      const active = get(activeWorkspaceAtom);
      if (active && active.id === args.workspaceId) {
        set(obsidianConfigAtom, resolved);
      }
      // Refresh the sidebar's per-workspace pin badge (default pins may have changed).
      void set(loadWorkspaceDefaultPinsAtom);
      return resolved;
    } catch (err) {
      console.warn("[obsidian] save_obsidian_config failed:", err);
      throw err;
    }
  },
);

/// Longer than the watcher groups its events, so the report of the last save is in.
const WATCHER_SETTLE_MS = 1_000;

interface OfferHold {
  editors: number;
  /// Bumped by each change of `editors`, so that only the newest release applies.
  generation: number;
  offers: Map<string, () => void>;
}

const holds = new Map<string, OfferHold>();

/// Holds the re-inject offers of a note while an editor of it is on screen: each autosave would
/// raise one. Call the answer when the editor leaves, with its last save.
export function holdNoteOffers(path: string): (saved: Promise<unknown>) => void {
  const hold = holds.get(path) ?? { editors: 0, generation: 0, offers: new Map() };
  holds.set(path, hold);
  hold.editors += 1;
  hold.generation += 1;
  return (saved) => {
    hold.editors -= 1;
    const generation = ++hold.generation;
    if (hold.editors > 0) return;
    void saved.finally(() => {
      setTimeout(() => {
        if (hold.generation !== generation) return;
        holds.delete(path);
        for (const show of hold.offers.values()) show();
      }, WATCHER_SETTLE_MS);
    });
  };
}

function isStillPinned(store: Store, { session_id, path }: PinnedNoteChangedPayload): boolean {
  const pins =
    store.get(pinnedNotesMapAtom)[session_id] ??
    store
      .get(workspacesAtom)
      .flatMap((workspace) => workspace.sessions)
      .find((session) => session.id === session_id)?.pinned_note_paths;
  return pins?.includes(path) ?? false;
}

function offerReinject(store: Store, payload: PinnedNoteChangedPayload): void {
  // A stopped session reads its pins again at its next launch.
  if (!store.get(liveSessionIdsAtom).has(payload.session_id)) return;
  const sessionName = store.get(sessionNameMapAtom).get(payload.session_id) ?? payload.session_id;
  // Route through toastsAtom so it also lands in the
  // notification history — an action toast the user may want to re-find.
  store.set(toastsAtom, {
    // Replaced on each change: an agent rewriting a note must not stack toasts over the ones
    // that hold unsaved text.
    id: `pinned-note:${payload.session_id}:${payload.path}`,
    message: "Pinned note updated",
    description: `${noteName(payload.path)} changed in Obsidian. Session "${sessionName}".`,
    type: "info",
    action: {
      label: "Re-inject updated version",
      onClick: () => {
        void invoke("reinject_pinned_note", {
          sessionId: payload.session_id,
          path: payload.path,
        }).catch((err) => {
          store.set(toastsAtom, {
            message: "Re-inject failed",
            description: String(err),
            type: "error",
          });
        });
      },
    },
  });
}

export async function setupObsidianListeners(store: Store): Promise<UnlistenFn[]> {
  const unlisteners: UnlistenFn[] = [];

  unlisteners.push(
    await listen<ObsidianConfigChangedPayload>("obsidian:config-changed", (payload) => {
      const active = store.get(activeWorkspaceAtom);
      if (active && active.id === payload.workspace_id) {
        store.set(obsidianConfigAtom, payload.config);
        void loadObsidianTemplates(active.id);
      }
      const selected = store.get(obsidianSelectedWorkspaceIdAtom);
      const effective = active?.id ?? selected;
      if (effective === payload.workspace_id) {
        store.set(obsidianSettingsResolvedAtom, payload.config);
      }
    }),
  );

  unlisteners.push(
    await listen<ObsidianTemplate[]>("obsidian:templates-updated", (payload) => {
      store.set(obsidianTemplatesAtom, payload);
    }),
  );

  // N2 hot reload: a pinned note changed on disk. Offer an explicit re-inject —
  // never automatic, so a running agent isn't surprised mid-turn.
  unlisteners.push(
    await listen<PinnedNoteChangedPayload>("vault:pinned-note-changed", (payload) => {
      const hold = holds.get(payload.path);
      if (!hold) return offerReinject(store, payload);
      // Checked again when shown: the session may stop or unpin the note meanwhile.
      hold.offers.set(payload.session_id, () => {
        if (isStillPinned(store, payload)) offerReinject(store, payload);
      });
    }),
  );

  const unsubWorkspace = store.sub(activeWorkspaceAtom, () => {
    const ws = store.get(activeWorkspaceAtom);
    store.set(loadObsidianConfigAtom);
    void loadObsidianTemplates(ws?.id ?? null);
  });
  unlisteners.push(unsubWorkspace as UnlistenFn);

  await store.set(loadObsidianConfigAtom);
  const ws = store.get(activeWorkspaceAtom);
  await loadObsidianTemplates(ws?.id ?? null);

  return unlisteners;
}
