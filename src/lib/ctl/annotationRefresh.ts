import type { createStore } from "jotai";
import {
  annotationMapAtom,
  specAnnotationMapAtom,
  type Annotation,
  type AnnotationType,
} from "@/stores/annotations";

export type AnnotationRefreshScope =
  | { kind: "plan"; sessionId: string }
  | { kind: "spec"; specPath: string };

export interface AnnotationRow {
  id: string;
  ann_type: string;
  target: string;
  content: string;
  start_meta: string;
  end_meta: string;
}

export function parseAnnotationRows(rows: AnnotationRow[]): Annotation[] {
  return rows.map((r) => ({
    id: r.id,
    type: r.ann_type as AnnotationType,
    target: r.target,
    content: r.content,
    startMeta: JSON.parse(r.start_meta || "{}"),
    endMeta: JSON.parse(r.end_meta || "{}"),
  }));
}

// Merge by id instead of replacing: addAnnotation saves without awaiting, so a
// replace would drop an annotation typed while the fetch was in flight.
function mergeById(current: Annotation[], fetched: Annotation[]): Annotation[] {
  const fetchedById = new Map(fetched.map((a) => [a.id, a]));
  const kept = current.map((a) => fetchedById.get(a.id) ?? a);
  const known = new Set(current.map((a) => a.id));
  return [...kept, ...fetched.filter((a) => !known.has(a.id))];
}

export function applyAnnotationRefresh(
  store: ReturnType<typeof createStore>,
  scope: AnnotationRefreshScope,
  rows: Annotation[],
  options?: { cleared?: boolean; deletedId?: string },
): void {
  const next = (current: Annotation[] | undefined) => {
    if (options?.cleared) return [];
    const kept = (current ?? []).filter((a) => a.id !== options?.deletedId);
    return mergeById(kept, rows.filter((a) => a.id !== options?.deletedId));
  };
  if (scope.kind === "plan") {
    store.set(annotationMapAtom, (prev) => ({ ...prev, [scope.sessionId]: next(prev[scope.sessionId]) }));
    return;
  }
  store.set(specAnnotationMapAtom, (prev) => ({ ...prev, [scope.specPath]: next(prev[scope.specPath]) }));
}
