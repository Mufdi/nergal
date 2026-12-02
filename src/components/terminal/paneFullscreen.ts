export type FullscreenPaneMode = "normal" | "shown" | "hidden";

export function fullscreenPaneModes(
  panes: { id: string }[],
  _focusedIndex: number,
  _fullscreen: boolean,
): { id: string; mode: FullscreenPaneMode }[] {
  return panes.map((p) => ({ id: p.id, mode: "normal" }));
}
