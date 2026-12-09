import { useCallback, useRef, useState } from "react";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { hintAriaLabel } from "@/lib/panelHints";
import { hintWidthBand, type SidebarHintMode, type SidebarRowHint } from "@/lib/sidebarHints";

export function PanelHintFooter({ hints }: { hints: SidebarRowHint[] }) {
  const [band, setBand] = useState<SidebarHintMode>("hidden");
  const observerRef = useRef<ResizeObserver | null>(null);
  const nodeRef = useCallback((node: HTMLDivElement | null) => {
    observerRef.current?.disconnect();
    observerRef.current = null;
    if (!node) return;
    setBand(hintWidthBand(node.getBoundingClientRect().width));
    const observer = new ResizeObserver((entries) => {
      setBand(hintWidthBand(entries[0]?.contentRect.width ?? 0));
    });
    observer.observe(node);
    observerRef.current = observer;
  }, []);

  return (
    <div ref={nodeRef} className="shrink-0">
      {band !== "hidden" && (
        <HintBar>
          {hints.map((hint) => (
            <Hint key={hint.label} keys={hint.keys}>
              {band === "full" ? hint.label : <span className="sr-only">{hintAriaLabel(hint)}</span>}
            </Hint>
          ))}
        </HintBar>
      )}
    </div>
  );
}
