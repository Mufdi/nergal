import type { createStore } from "jotai";
import type { Annotation } from "@/stores/annotations";

export type AnnotationRefreshScope =
  | { kind: "plan"; sessionId: string }
  | { kind: "spec"; specPath: string };

export function applyAnnotationRefresh(
  _store: ReturnType<typeof createStore>,
  _scope: AnnotationRefreshScope,
  _rows: Annotation[],
  _options?: { cleared?: boolean },
): void {}
