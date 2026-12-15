export type InterceptKind = "overlay" | "move" | "action";

export interface InterceptChord {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta?: boolean;
  code: string;
  kind: InterceptKind;
}

export interface InterceptSource {
  id: string;
  keys: string;
}

export type BrowserChildKeyAction =
  | "NewTab"
  | "CloseTab"
  | "NextTab"
  | "PrevTab"
  | "Reload"
  | "HardReload"
  | "ToggleMode"
  | "replay";

export function buildIntercepts(
  _registry: InterceptSource[],
  _overrides: Record<string, string>,
): InterceptChord[] {
  throw new Error("not implemented");
}

export function browserChildKeyAction(_keys: string): BrowserChildKeyAction {
  throw new Error("not implemented");
}

export function replayTarget(): EventTarget {
  throw new Error("not implemented");
}
