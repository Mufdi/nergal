export type MouseUpAction = "finish-drag" | "send-release" | "none";

export interface MouseUpState {
  isDragging: boolean;
  isAltScreen: boolean;
  suppressRelease: boolean;
}

export function mouseUpAction(_state: MouseUpState): MouseUpAction {
  return "none";
}

export function suppressReleaseOnPress(_detail: number): boolean {
  return true;
}
