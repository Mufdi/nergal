import { atom, type Getter, type Setter } from "jotai";
import { generateId, invoke } from "@/lib/tauri";
import { withBoundedEntry } from "@/lib/boundedRecord";
import {
  buildGuide,
  pageOf,
  sectionIndexOf,
  startsCollapsed,
  type Guide,
  type GuideResult,
} from "@/lib/prGuide";
import { prAnnotationsKey } from "@/stores/git";

const PR_GUIDE_MAX = 8;

export type PrViewMode = "diff" | "guide";

export interface PrGuideEntry {
  guide: Guide;
  active: number;
  /// Chunks the user expanded or collapsed; the others keep the start state of their page.
  collapsed: Record<number, boolean>;
}

export interface PrGuideError {
  code: string;
  message?: string;
}

// All keyed by `prAnnotationsKey`, and outside the viewer so a run survives its unmount.
export const prViewModeMapAtom = atom<Record<string, PrViewMode | undefined>>({});
export const prGuideMapAtom = atom<Record<string, PrGuideEntry>>({});
export const prGuideJobMapAtom = atom<Record<string, string | undefined>>({});
export const prGuideErrorMapAtom = atom<Record<string, PrGuideError | undefined>>({});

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
      set(prGuideMapAtom, (prev) =>
        withBoundedEntry(prev, key, { guide, active: guide.order[0] ?? 0, collapsed: {} }, PR_GUIDE_MAX),
      );
    } catch (err) {
      if (!current()) return;
      const error = asError(err);
      if (error.code !== "cancelled") set(prGuideErrorMapAtom, (prev) => ({ ...prev, [key]: error }));
    }
    set(prGuideJobMapAtom, (prev) => ({ ...prev, [key]: undefined }));
  },
);

export const cancelPrGuideAtom = atom(null, (get, set, key: string) => {
  const requestId = get(prGuideJobMapAtom)[key];
  if (!requestId) return;
  set(prGuideJobMapAtom, (prev) => ({ ...prev, [key]: undefined }));
  invoke("cancel_pr_guide", { requestId }).catch((err) => console.error("[pr] cancel guide failed:", err));
});

function updateEntry(get: Getter, set: Setter, key: string, patch: (entry: PrGuideEntry) => Partial<PrGuideEntry>) {
  const entry = get(prGuideMapAtom)[key];
  if (entry) set(prGuideMapAtom, (prev) => ({ ...prev, [key]: { ...entry, ...patch(entry) } }));
}

export const selectGuideChunkAtom = atom(null, (get, set, { key, chunk }: { key: string; chunk: number }) => {
  updateEntry(get, set, key, () => ({ active: chunk }));
});

export const stepGuideChunkAtom = atom(null, (get, set, { key, step }: { key: string; step: -1 | 1 }) => {
  updateEntry(get, set, key, ({ guide, active }) => ({
    active: guide.order[guide.order.indexOf(active) + step] ?? active,
  }));
});

export const stepGuideSectionAtom = atom(null, (get, set, { key, step }: { key: string; step: -1 | 1 }) => {
  updateEntry(get, set, key, ({ guide, active }) => ({
    active: guide.sections[sectionIndexOf(guide, active) + step]?.chunks[0] ?? active,
  }));
});

export function isChunkCollapsed({ guide, collapsed }: PrGuideEntry, chunk: number): boolean {
  const section = guide.sections[sectionIndexOf(guide, chunk)];
  if (!section) return false;
  return collapsed[chunk] ?? startsCollapsed(guide, pageOf(section, chunk).chunks).has(chunk);
}

export const toggleGuideChunkAtom = atom(null, (get, set, { key, chunk }: { key: string; chunk: number }) => {
  updateEntry(get, set, key, (entry) => ({
    collapsed: { ...entry.collapsed, [chunk]: !isChunkCollapsed(entry, chunk) },
  }));
});
