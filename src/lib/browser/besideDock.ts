export type DockSide = "left" | "right";

export function besideDockSide(visibleChildren: number): DockSide {
  return visibleChildren > 0 ? "left" : "right";
}

export function requestCardSideClass(visibleChildren: number): "left-3" | "right-3" {
  return besideDockSide(visibleChildren) === "left" ? "left-3" : "right-3";
}
