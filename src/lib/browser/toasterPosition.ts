import { besideDockSide } from "./besideDock";

export type ToasterPosition = "bottom-left" | "bottom-right";

export function toasterPosition(visibleChildren: number): ToasterPosition {
  return `bottom-${besideDockSide(visibleChildren)}`;
}
