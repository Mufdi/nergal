import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { useGroupRef } from "react-resizable-panels";
import { paneLayoutAtom } from "@/stores/workspace";
import { appStore } from "@/stores/jotaiStore";
import { readingTerminalAtom } from "@/stores/readingMode";
import { focusZoneAtom } from "@/stores/shortcuts";
import { terminalFullscreenAtom } from "@/stores/layout";
import { focusPaneByKeyAction, setPaneSizesAction } from "@/stores/panes";
import { setShellDisposer } from "@/stores/shellPanes";
import { hasOpenDialog } from "@/lib/dialogOpen";
import { restoreFocusTerminalReady, setRestoreFocusHandler } from "@/stores/layoutPersistence";
import { clampedPaneMinPx, paneMinWidthPx } from "@/lib/paneLayout";
import { applyEqualPaneLayout } from "@/lib/equalPaneLayout";
import { cn } from "@/lib/utils";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { terminalFontSizeAtom } from "@/stores/textSizeAtoms";
import * as terminalService from "./terminalService";
import { TerminalPane } from "./TerminalPane";
import { fullscreenPaneModes } from "./paneFullscreen";
import { findZoneTarget } from "./findBarEvent";

/// Thin React wrapper over the canvas terminal service. The service owns all
/// DOM containers, PTY subscriptions, and render state outside React's
/// lifecycle — this component lays out one pane per layout entry and signals
/// focus intent via atoms.
export function TerminalManager() {
  const layout = useAtomValue(paneLayoutAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const fullscreen = useAtomValue(terminalFullscreenAtom);
  // The pane minimum below is measured in cells.
  useAtomValue(terminalFontSizeAtom);
  const setPaneSizes = useSetAtom(setPaneSizesAction);
  const focusPaneByKey = useSetAtom(focusPaneByKeyAction);
  const groupRef = useGroupRef();
  const [rowEl, setRowEl] = useState<HTMLDivElement | null>(null);
  const [rowWidth, setRowWidth] = useState(0);

  const { panes, focusedIndex } = layout;
  const multiPane = panes.length >= 2;
  const idKey = panes.map((p) => p.id).join(",");

  useEffect(() => {
    if (!rowEl) return;
    const observer = new ResizeObserver(() => setRowWidth(rowEl.getBoundingClientRect().width));
    observer.observe(rowEl);
    setRowWidth(rowEl.getBoundingClientRect().width);
    return () => observer.disconnect();
  }, [rowEl]);

  const pendingIdsRef = useRef<string[] | null>(null);

  const flushPendingLayout = useCallback(() => {
    const ids = pendingIdsRef.current;
    const group = groupRef.current;
    if (!ids || !group) return;
    if (applyEqualPaneLayout(group, ids)) pendingIdsRef.current = null;
  }, [groupRef]);

  useEffect(() => {
    pendingIdsRef.current = idKey.split(",");
    flushPendingLayout();
  }, [idKey, flushPendingLayout]);

  const modes = useMemo(
    () => fullscreenPaneModes(panes, focusedIndex, fullscreen),
    [panes, focusedIndex, fullscreen],
  );
  const modeKey = modes.map((m) => m.mode).join(",");
  useEffect(() => {
    const frame = requestAnimationFrame(() => terminalService.fitAllPanes());
    return () => cancelAnimationFrame(frame);
  }, [modeKey]);

  useEffect(() => {
    terminalService.setCenterFocusListener((key) => focusPaneByKey(key));
    return () => terminalService.setCenterFocusListener(null);
  }, [focusPaneByKey]);

  const setFocusZone = useSetAtom(focusZoneAtom);
  useEffect(() => {
    terminalService.setFindZoneListener((region, key) => {
      const { paneKey, zone } = findZoneTarget(region, key);
      if (paneKey !== null) focusPaneByKey(paneKey);
      setFocusZone(zone);
    });
    return () => terminalService.setFindZoneListener(null);
  }, [focusPaneByKey, setFocusZone]);

  useEffect(() => {
    setShellDisposer(terminalService.disposeShellPane);
    return () => setShellDisposer(null);
  }, []);

  useEffect(() => {
    setRestoreFocusHandler(() => terminalService.focusActive());
    terminalService.setTerminalReadyListener(restoreFocusTerminalReady);
    return () => {
      setRestoreFocusHandler(null);
      terminalService.setTerminalReadyListener(null);
    };
  }, []);

  useEffect(() => {
    terminalService.setDeferredFocusGuard(
      () => appStore.get(focusZoneAtom) === "terminal" && !hasOpenDialog(),
    );
    return () => terminalService.setDeferredFocusGuard(null);
  }, []);

  useEffect(
    () => appStore.sub(readingTerminalAtom, () => requestAnimationFrame(() => terminalService.fitAllPanes())),
    [],
  );

  // When the global focus zone flips to "terminal" (e.g. Ctrl+Ñ toggle,
  // pane cycle), snap focus back into the terminal's input surface so the
  // user doesn't need to click to start typing.
  useEffect(() => {
    if (focusZone === "terminal") {
      terminalService.focusActive();
    }
  }, [focusZone]);

  const minSize = multiPane
    ? `${clampedPaneMinPx(rowWidth, panes.length, paneMinWidthPx(terminalService.cellCssWidth()))}px`
    : undefined;

  return (
    <ResizablePanelGroup
      orientation="horizontal"
      data-pane-row=""
      groupRef={groupRef}
      elementRef={setRowEl}
      onLayoutChange={flushPendingLayout}
      onLayoutChanged={(sizes) => {
        flushPendingLayout();
        // Hidden panels report a collapsed width that would overwrite the saved split.
        if (modeKey.includes("hidden")) return;
        setPaneSizes(sizes);
      }}
    >
      {panes.map((pane, i) => (
        <Fragment key={pane.id}>
          {i > 0 && <ResizableHandle className={cn(modes[i].mode !== "normal" && "hidden")} />}
          <ResizablePanel
            id={pane.id}
            defaultSize={`${pane.size}%`}
            minSize={minSize}
            data-pane-fullscreen={modes[i].mode}
          >
            <TerminalPane
              pane={pane}
              index={i}
              focused={i === focusedIndex}
              multiPane={multiPane}
              fullscreen={fullscreen}
            />
          </ResizablePanel>
        </Fragment>
      ))}
    </ResizablePanelGroup>
  );
}
