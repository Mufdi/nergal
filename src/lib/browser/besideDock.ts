export type DockSide = "left" | "right";

export function besideDockSide(_visibleChildren: number): DockSide {
  return "right";
}

export function requestCardSideClass(_visibleChildren: number): "left-3" | "right-3" {
  return "right-3";
}
