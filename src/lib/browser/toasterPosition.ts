export type ToasterPosition = "bottom-left" | "bottom-right";

export function toasterPosition(visibleChildren: number): ToasterPosition {
  return visibleChildren > 0 ? "bottom-left" : "bottom-right";
}
