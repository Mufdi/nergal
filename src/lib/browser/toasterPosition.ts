const CORNERS = ["top-left", "top-right", "bottom-left", "bottom-right"] as const;

export type ToasterPosition = (typeof CORNERS)[number];

export function toasterPosition(
  visibleChildren: number,
  corner?: string,
  browserCorner?: string,
): ToasterPosition {
  const stored = visibleChildren > 0 ? browserCorner : corner;
  // A native page covers anything drawn over it, and it docks on the right.
  const fallback = visibleChildren > 0 ? "bottom-left" : "bottom-right";
  return CORNERS.find((known) => known === stored) ?? fallback;
}
