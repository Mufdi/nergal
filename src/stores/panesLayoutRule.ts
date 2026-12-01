export function panesCollapseKey(_paneCount: number, _activeSessionId: string | null): string {
  return "";
}

export function shouldApplyPreset(_args: {
  sessionChanged: boolean;
  presetChanged: boolean;
  paneCount: number;
}): boolean {
  return false;
}

export function planReviewMayOpen(
  _rightCollapsedMap: Record<string, boolean>,
  _collapseKey: string,
): boolean {
  return false;
}
