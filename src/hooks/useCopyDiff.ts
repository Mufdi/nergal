import { useCallback } from "react";
import { useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import type { ModelSection } from "@/lib/diffModel";
import { toastsAtom } from "@/stores/toast";

/// Zones with a C of their own, or whose keys are never for the diff.
const OTHER_ZONES = ["sidebar", "activity", "linear", "clickup"]
  .map((zone) => `[data-focus-zone='${zone}']`)
  .join(",");

export const ownsCopyKeys = (target: Element | null): boolean => !target?.closest?.(OTHER_ZONES);

export function useCopyDiff() {
  const setToasts = useSetAtom(toastsAtom);
  const copy = useCallback(
    (text: string, message: string) => {
      void invoke("terminal_clipboard_write", { text })
        .then(() => setToasts({ message, type: "success", skipHistory: true }))
        .catch(() => setToasts({ message: "Copy failed", type: "error", skipHistory: true }));
    },
    [setToasts],
  );
  const copyChunk = useCallback((patch: string | null) => {
    if (patch !== null) copy(patch, "Chunk copied");
  }, [copy]);
  const copySections = useCallback((sections: ModelSection[]) => {
    if (sections.length > 0) copy(sections.map((section) => section.text).join(""), "Diff copied");
  }, [copy]);
  return { copyChunk, copySections };
}
