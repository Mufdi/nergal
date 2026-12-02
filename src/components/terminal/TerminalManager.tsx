import { Fragment, useEffect, useState } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { useGroupRef } from "react-resizable-panels";
import { paneLayoutAtom } from "@/stores/workspace";
import { appStore } from "@/stores/jotaiStore";
import { readingTerminalAtom } from "@/stores/readingMode";
import { focusZoneAtom } from "@/stores/shortcuts";
import { terminalFullscreenAtom } from "@/stores/layout";
import { focusPaneBySessionAction, setPaneSizesAction } from "@/stores/panes";
import { clampedPaneMinPx, paneMinWidthPx } from "@/lib/paneLayout";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import * as terminalService from "./terminalService";
import { TerminalPane } from "./TerminalPane";

/// Thin React wrapper over the canvas terminal service. The service owns all
/// DOM containers, PTY subscriptions, and render state outside React's
/// lifecycle — this component lays out one pane per layout entry and signals
/// focus intent via atoms.
export function TerminalManager() {
  const layout = useAtomValue(paneLayoutAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const fullscreen = useAtomValue(terminalFullscreenAtom);
  const setPaneSizes = useSetAtom(setPaneSizesAction);
  const focusPaneBySession = useSetAtom(focusPaneBySessionAction);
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

  useEffect(() => {
    const ids = idKey.split(",");
    groupRef.current?.setLayout(Object.fromEntries(ids.map((id) => [id, 100 / ids.length])));
  }, [idKey, groupRef]);

  useEffect(() => {
    terminalService.setCenterFocusListener((key) => focusPaneBySession(key));
    return () => terminalService.setCenterFocusListener(null);
  }, [focusPaneBySession]);

  useEffect(() => {
    terminalService.setDeferredFocusGuard(
      () =>
        appStore.get(focusZoneAtom) === "terminal" &&
        !document.querySelector('[data-slot="dialog-content"], [role="dialog"]'),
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
      onLayoutChanged={(sizes) => setPaneSizes(sizes)}
    >
      {panes.map((pane, i) => (
        <Fragment key={pane.id}>
          {i > 0 && <ResizableHandle />}
          <ResizablePanel id={pane.id} defaultSize={`${pane.size}%`} minSize={minSize}>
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
