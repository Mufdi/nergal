export type FullscreenPaneMode = "normal" | "shown" | "hidden";

export function fullscreenPaneModes(
  panes: { id: string }[],
  focusedIndex: number,
  fullscreen: boolean,
): { id: string; mode: FullscreenPaneMode }[] {
  if (!fullscreen || panes.length < 2) return panes.map((p) => ({ id: p.id, mode: "normal" }));
  return panes.map((p, i) => ({ id: p.id, mode: i === focusedIndex ? "shown" : "hidden" }));
}
