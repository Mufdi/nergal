import { useCallback, useEffect, useRef } from "react";
import { useAtomValue } from "jotai";
import { TooltipProvider } from "@/components/ui/tooltip";
import {
  VaultNoteBody,
  VaultObsidianAction,
  VaultTitleContent,
  useVaultNote,
} from "@/components/linear/LinearVaultNote";
import { focusZoneAtom } from "@/stores/shortcuts";
import { tabOpenedSignalAtom } from "@/stores/rightPanel";
import type { VaultIssueTarget } from "@/stores/linearVaultTab";

export function LinearVaultIssueTab({ target }: { target: VaultIssueTarget }) {
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const focusZone = useAtomValue(focusZoneAtom);
  const tabOpenedSignal = useAtomValue(tabOpenedSignalAtom);
  const inScope = useCallback((el: HTMLElement | null) => !!el && !!wrapperRef.current?.contains(el), []);
  const getRoot = useCallback(() => wrapperRef.current, []);
  const v = useVaultNote({ target, variant: "tab", inScope, getRoot });

  // Same re-focus contract as LinearIssueTab: the tab stays mounted while the
  // terminal steals the zone, so a mount-only focus would not restore the cursor.
  useEffect(() => {
    if (focusZone !== "panel") return;
    const root = wrapperRef.current;
    if (!root || root.contains(document.activeElement)) return;
    const id = requestAnimationFrame(() => {
      root.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(id);
  }, [focusZone, tabOpenedSignal]);

  return (
    <div ref={wrapperRef} tabIndex={0} className="flex h-full flex-col outline-none">
      <div className="flex shrink-0 items-center gap-1 border-b border-border/50 px-2 py-1">
        <TooltipProvider delay={0}>
          <div className="flex min-w-0 flex-1 items-center gap-1.5">
            <VaultTitleContent id={target.id} note={v.note} />
          </div>
          <VaultObsidianAction onClick={v.openNoteInObsidian} navKey={v.navKey} />
        </TooltipProvider>
      </div>
      <div className="min-h-0 flex-1">
        <TooltipProvider delay={0}>
          <VaultNoteBody v={v} layout="tab" />
        </TooltipProvider>
      </div>
    </div>
  );
}
