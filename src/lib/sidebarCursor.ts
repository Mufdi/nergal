import { currentIndex, moveCursor } from "@/lib/collapsedSidebar";

export function nextSidebarCursor(selected: boolean[], direction: "up" | "down"): number {
  return moveCursor(currentIndex(selected), selected.length, direction === "down" ? "ArrowDown" : "ArrowUp");
}
