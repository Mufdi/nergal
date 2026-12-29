import { atom, type Getter, type Setter } from "jotai";
import { isDescriptionTooComplex } from "@/lib/markdown/previewGuard";
import { generateId, invoke } from "@/lib/tauri";
import { withBoundedEntry } from "@/lib/boundedRecord";
import {
  buildGuide,
  carryReviewed,
  chunkBeside,
  contentKeys,
  entryAt,
  isChunkCollapsed,
  sectionStartBeside,
  type ChangesPlace,
  type Guide,
  type GuideResult,
  type PrGuideEntry,
} from "@/lib/prGuide";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { prAnnotationsKey } from "@/stores/git";

const PR_GUIDE_MAX = 8;

export type PrViewMode = "diff" | "guide";

export interface PrGuideError {
  code: string;
  message?: string;
}

// All keyed by `prAnnotationsKey`, and outside the viewer so a run survives its unmount.
export const prViewModeMapAtom = atom<Record<string, PrViewMode | undefined>>({});
export const prGuideMapAtom = atom<Record<string, PrGuideEntry>>({});
export const prGuideJobMapAtom = atom<Record<string, string | undefined>>({});
/// Also holds the mark of a cancelled run, with the code `cancelled`. It is no error to show, but
/// like one it keeps the next switch to the view from starting a run.
export const prGuideErrorMapAtom = atom<Record<string, PrGuideError | undefined>>({});
export const prChangesPlaceMapAtom = atom<Record<string, ChangesPlace>>({});

export const setPrViewModeAtom = atom(null, (_get, set, { key, view }: { key: string; view: PrViewMode }) => {
  set(prViewModeMapAtom, (prev) => ({ ...prev, [key]: view }));
});

function asError(err: unknown): PrGuideError {
  const { code, message } = (typeof err === "object" && err !== null ? err : {}) as Partial<PrGuideError>;
  return code ? { code, message } : { code: "failed", message: String(err) };
}

export const writePrGuideAtom = atom(
  null,
  async (get, set, { workspaceId, prNumber }: { workspaceId: string; prNumber: number }) => {
    const key = prAnnotationsKey(workspaceId, prNumber);
    if (get(prGuideJobMapAtom)[key]) return;
    const requestId = generateId("guide");
    set(prGuideJobMapAtom, (prev) => ({ ...prev, [key]: requestId }));
    set(prGuideErrorMapAtom, (prev) => ({ ...prev, [key]: undefined }));
    const current = () => get(prGuideJobMapAtom)[key] === requestId;
    try {
      const result = await invoke<GuideResult>("generate_pr_guide", { requestId, workspaceId, prNumber });
      if (!current()) return;
      const guide = buildGuide(result, Date.now());
      const previous = get(prGuideMapAtom)[key];
      const place = previous ? undefined : get(prChangesPlaceMapAtom)[key];
      const { active } = entryAt(guide, place);
      const entry = { guide, active, collapsed: {}, reviewed: carryReviewed(previous, guide) };
      set(prGuideMapAtom, (prev) => withBoundedEntry(prev, key, entry, PR_GUIDE_MAX));
      set(prChangesPlaceMapAtom, ({ [key]: _used, ...others }) => others);
    } catch (err) {
      if (!current()) return;
      const error = asError(err);
      set(prGuideErrorMapAtom, (prev) => ({ ...prev, [key]: error }));
    }
    set(prGuideJobMapAtom, (prev) => ({ ...prev, [key]: undefined }));
  },
);

/// The user's own switch to the Guide view, and the only start of a run without a press of its
/// button. It sends code to a model, so call it from the handler of that gesture and never from an
/// effect, a restore or an agent command.
export const switchToGuideAtom = atom(
  null,
  (get, set, { workspaceId, prNumber }: { workspaceId: string; prNumber: number }) => {
    const key = prAnnotationsKey(workspaceId, prNumber);
    if (get(prViewModeMapAtom)[key] === "guide") return;
    set(setPrViewModeAtom, { key, view: "guide" });
    // Until the saved config is known, the default `true` could hide a saved "off".
    if (!get(configLoadedAtom) || get(configAtom).pr_guide_auto !== true) return;
    if (get(prGuideMapAtom)[key] || get(prGuideErrorMapAtom)[key]) return;
    void set(writePrGuideAtom, { workspaceId, prNumber });
  },
);

export const cancelPrGuideAtom = atom(null, (get, set, key: string) => {
  const requestId = get(prGuideJobMapAtom)[key];
  if (!requestId) return;
  set(prGuideJobMapAtom, (prev) => ({ ...prev, [key]: undefined }));
  set(prGuideErrorMapAtom, (prev) => ({ ...prev, [key]: { code: "cancelled" } }));
  invoke("cancel_pr_guide", { requestId }).catch((err) => console.error("[pr] cancel guide failed:", err));
});

export interface GuideTarget {
  key: string;
  /// What the viewer shows while no guide is written: the changes of its own diff.
  changes: Guide | null;
}

type Move = (entry: PrGuideEntry) => { active?: number; collapsed?: Record<number, boolean> };

function moveIn(get: Getter, set: Setter, { key, changes }: GuideTarget, move: Move) {
  const written = get(prGuideMapAtom)[key];
  if (written) {
    set(prGuideMapAtom, (prev) => ({ ...prev, [key]: { ...written, ...move(written) } }));
    return;
  }
  if (!changes) return;
  const place = get(prChangesPlaceMapAtom)[key] ?? { active: null, toggled: {} };
  const shown = entryAt(changes, place);
  const { active = shown.active, collapsed = {} } = move(shown);
  const toggled = Object.entries(collapsed);
  if (active === shown.active && toggled.length === 0) return;
  const keys = contentKeys(changes.hunks);
  const next: ChangesPlace = {
    active: active === shown.active ? place.active : keys[active - 1],
    toggled: { ...place.toggled, ...Object.fromEntries(toggled.map(([n, value]) => [keys[Number(n) - 1], value])) },
  };
  set(prChangesPlaceMapAtom, (prev) => withBoundedEntry(prev, key, next, PR_GUIDE_MAX));
}

export const selectGuideChunkAtom = atom(null, (get, set, { chunk, ...target }: GuideTarget & { chunk: number }) => {
  moveIn(get, set, target, () => ({ active: chunk }));
});

export const stepGuideChunkAtom = atom(null, (get, set, { step, ...target }: GuideTarget & { step: -1 | 1 }) => {
  moveIn(get, set, target, ({ guide, active }) => ({ active: chunkBeside(guide, active, step) }));
});

export const stepGuideSectionAtom = atom(null, (get, set, { step, ...target }: GuideTarget & { step: -1 | 1 }) => {
  moveIn(get, set, target, ({ guide, active }) => ({ active: sectionStartBeside(guide, active, step) }));
});

export const toggleGuideChunkAtom = atom(null, (get, set, { chunk, ...target }: GuideTarget & { chunk: number }) => {
  moveIn(get, set, target, (entry) => ({
    collapsed: { ...entry.collapsed, [chunk]: !isChunkCollapsed(entry, chunk) },
  }));
});

export const toggleGuideReviewedAtom = atom(null, (get, set, { key, section }: { key: string; section: number }) => {
  const entry = get(prGuideMapAtom)[key];
  if (!entry?.guide.sections[section]?.chunks.length) return;
  const reviewed = new Set(entry.reviewed);
  if (!reviewed.delete(section)) reviewed.add(section);
  set(prGuideMapAtom, (prev) => ({ ...prev, [key]: { ...entry, reviewed } }));
});

export interface PrDescription {
  body: string;
  cut: boolean;
  /// Too complex to show. Such a text is neither parsed nor sent for translation.
  refused: boolean;
  readFor: string;
}

export interface PrDescriptionState {
  /// The last good read, kept until a newer one arrives.
  shown: PrDescription | null;
  reading: { updatedAt: string } | null;
  failedFor: string | null;
}

const UNREAD: PrDescriptionState = { shown: null, reading: null, failedFor: null };

export const prDescriptionMapAtom = atom<Record<string, PrDescriptionState>>({});

interface DescriptionRequest {
  workspaceId: string;
  prNumber: number;
  updatedAt: string;
  retry?: boolean;
}

export const readPrDescriptionAtom = atom(
  null,
  async (get, set, { workspaceId, prNumber, updatedAt, retry = false }: DescriptionRequest) => {
    const key = prAnnotationsKey(workspaceId, prNumber);
    const before = get(prDescriptionMapAtom)[key] ?? UNREAD;
    if (before.reading?.updatedAt === updatedAt) return;
    if (!retry && (before.shown?.readFor === updatedAt || before.failedFor === updatedAt)) return;
    const save = (patch: Partial<PrDescriptionState>) =>
      set(prDescriptionMapAtom, (prev) =>
        withBoundedEntry(prev, key, { ...(prev[key] ?? UNREAD), ...patch }, PR_GUIDE_MAX),
      );
    const reading = { updatedAt };
    save({ reading, failedFor: null });
    const current = () => get(prDescriptionMapAtom)[key]?.reading === reading;
    try {
      const { body, cut } = await invoke<{ body: string; cut: boolean }>("get_pr_description", { workspaceId, prNumber });
      if (!current()) return;
      const known = get(prDescriptionMapAtom)[key].shown;
      const refused = known?.body === body ? known.refused : isDescriptionTooComplex(body);
      save({ shown: { body, cut, refused, readFor: updatedAt }, reading: null });
    } catch {
      if (current()) save({ reading: null, failedFor: updatedAt });
    }
  },
);

export const refusePrDescriptionAtom = atom(null, (get, set, { key, body }: { key: string; body: string }) => {
  const state = get(prDescriptionMapAtom)[key];
  if (state?.shown?.body !== body || state.shown.refused) return;
  const shown = { ...state.shown, refused: true };
  set(prDescriptionMapAtom, (prev) => ({ ...prev, [key]: { ...state, shown } }));
});
