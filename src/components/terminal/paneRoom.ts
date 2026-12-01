import { maxPaneCount, paneMinWidthPx } from "@/lib/paneLayout";
import { cellCssWidth } from "./terminalService";

export function measurePaneCapacity(): number {
  const row = document.querySelector<HTMLElement>("[data-pane-row]");
  if (!row) return 1;
  return maxPaneCount(row.getBoundingClientRect().width, paneMinWidthPx(cellCssWidth()));
}
