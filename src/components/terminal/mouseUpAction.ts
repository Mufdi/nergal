export type MouseUpAction = "finish-drag" | "send-release" | "none";

export interface MouseUpState {
  isDragging: boolean;
  isAltScreen: boolean;
  suppressRelease: boolean;
}

export function mouseUpAction(state: MouseUpState): MouseUpAction {
  if (state.isDragging) return "finish-drag";
  if (state.isAltScreen && !state.suppressRelease) return "send-release";
  return "none";
}

export function suppressReleaseOnPress(detail: number): boolean {
  return detail === 3;
}
