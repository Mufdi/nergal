import { paneCapacity, paneMinWidthPx } from "@/lib/paneLayout";
import { cellCssWidth } from "./terminalService";

export function measurePaneCapacity(): number {
  const row = document.querySelector<HTMLElement>("[data-pane-row]");
  if (!row) return 1;
  const right = document.querySelector<HTMLElement>('[data-panel][id="right"]');
  return paneCapacity(
    row.getBoundingClientRect().width,
    right?.getBoundingClientRect().width ?? 0,
    paneMinWidthPx(cellCssWidth()),
  );
}
