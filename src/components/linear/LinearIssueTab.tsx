import { useEffect, useRef, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { TooltipProvider } from "@/components/ui/tooltip";
import { focusZoneAtom } from "@/stores/shortcuts";
import { tabOpenedSignalAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";
import {
  activeSessionLinearIssueAtom,
  activeSessionLinearPinsAtom,
  linearClosureOfferAtom,
  reinjectIssueAction,
  requestBindIssueAction,
  requestSendIssueAction,
  spawnWorktreeWithIssueAction,
  togglePinIssueAction,
} from "@/stores/linear";
import {
  LinearIssueBody,
  LinearIssueHistoryNav,
  LinearIssueTitleContent,
  LinearVerbToolbar,
  useLinearIssueController,
} from "@/components/linear/LinearTaskView";

const VERB_KEYS = ["KeyS", "KeyW", "KeyP", "KeyB", "KeyR", "KeyC"];

export function LinearIssueTab({ issueId: rootIssueId }: { issueId: string }) {
  const [issueId, setIssueId] = useState(rootIssueId);
  // Drill-in only ever sets a concrete id; null is the modal's close path.
  const c = useLinearIssueController({
    issueId,
    setIssueId: (id) => {
      if (id !== null) setIssueId(id);
    },
    autoFocus: false,
  });
  const wrapperRef = useRef<HTMLDivElement | null>(null);

  const boundIssueId = useAtomValue(activeSessionLinearIssueAtom);
  const pinnedIssueIds = useAtomValue(activeSessionLinearPinsAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const tabOpenedSignal = useAtomValue(tabOpenedSignalAtom);
  const requestSend = useSetAtom(requestSendIssueAction);
  const spawnWorktree = useSetAtom(spawnWorktreeWithIssueAction);
  const togglePin = useSetAtom(togglePinIssueAction);
  const requestBind = useSetAtom(requestBindIssueAction);
  const reinject = useSetAtom(reinjectIssueAction);
  const setClosureOffer = useSetAtom(linearClosureOfferAtom);

  const live = useRef({ issueId: c.issueId, boundIssueId, pinnedIssueIds, activeSessionId });
  live.current = { issueId: c.issueId, boundIssueId, pinnedIssueIds, activeSessionId };

  // The tab stays mounted while the terminal or prompt steals the zone, so a
  // mount-only focus would not restore the keyboard cursor on return. The
  // signal re-runs it when opening an already-active tab does not remount it;
  // it registers its rAF before RightPanel's card focus, which then yields.
  useEffect(() => {
    if (focusZone !== "panel") return;
    const root = wrapperRef.current;
    if (!root || root.contains(document.activeElement)) return;
    const id = requestAnimationFrame(() => {
      root.querySelector<HTMLElement>("[data-linear-nav-root]")?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(id);
  }, [focusZone, tabOpenedSignal]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (!VERB_KEYS.includes(e.code)) return;
      const target = e.target as HTMLElement | null;
      const inField =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        !!target?.closest(".cm-editor") ||
        target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      if (!wrapperRef.current?.contains(target)) return;
      const { issueId: id, boundIssueId, pinnedIssueIds, activeSessionId } = live.current;
      if (!id) return;
      if (e.code === "KeyS") {
        e.preventDefault();
        requestSend(id);
      } else if (e.code === "KeyW") {
        e.preventDefault();
        void spawnWorktree(id);
      } else if (e.code === "KeyP") {
        e.preventDefault();
        void togglePin(id);
      } else if (e.code === "KeyB") {
        e.preventDefault();
        void requestBind(id);
      } else if (e.code === "KeyR") {
        if (id === boundIssueId || pinnedIssueIds.includes(id)) {
          e.preventDefault();
          void reinject(id);
        }
      } else if (e.code === "KeyC") {
        if (activeSessionId) {
          e.preventDefault();
          setClosureOffer({ issueId: id, sessionId: activeSessionId });
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [requestSend, spawnWorktree, togglePin, requestBind, reinject, setClosureOffer]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (!e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
      const t = e.target as HTMLElement | null;
      if (t?.tagName === "TEXTAREA" || t?.tagName === "INPUT") return;
      if (!wrapperRef.current?.contains(t)) return;
      e.preventDefault();
      c.stepHistory(e.code === "ArrowLeft" ? -1 : 1);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [c.stepHistory]);

  return (
    <div ref={wrapperRef} className="flex h-full flex-col">
      <div className="flex shrink-0 items-center gap-1 border-b border-border/50 px-2 py-1">
        <TooltipProvider delay={0}>
          <LinearIssueHistoryNav c={c} />
          <div className="flex min-w-0 flex-1 items-center gap-1.5">
            <LinearIssueTitleContent c={c} />
          </div>
          {c.issueId && <LinearVerbToolbar issueId={c.issueId} />}
        </TooltipProvider>
      </div>
      <div className="min-h-0 flex-1">
        <LinearIssueBody c={c} layout="tab" />
      </div>
    </div>
  );
}
