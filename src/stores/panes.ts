import { atom } from "jotai";
import type { OpenPaneResult, PaneDir } from "@/lib/paneLayout";

export const openInNewPaneAction = atom(
  null,
  (_get, _set, _args: { sessionId: string; capacity: number }): OpenPaneResult => "focused",
);

export const replaceFocusedPaneAction = atom(null, (_get, _set, _sessionId: string) => {});

export const closePaneAction = atom(null, (_get, _set, _index: number) => {});

export const closeFocusedPaneAction = atom(null, () => {});

export const focusPaneAction = atom(null, (_get, _set, _index: number) => {});

export const focusPaneBySessionAction = atom(null, (_get, _set, _sessionId: string) => {});

export const focusNeighborPaneAction = atom(null, (_get, _set, _dir: PaneDir): boolean => false);

export const removeSessionsFromPanesAction = atom(
  null,
  (_get, _set, _sessionIds: string[]): boolean => false,
);

export const reopenPaneAction = atom(
  null,
  (_get, _set, _args: { sessionId: string; index: number; focus: boolean }) => {},
);

export const setPaneSizesAction = atom(null, (_get, _set, _sizes: Record<string, number>) => {});
