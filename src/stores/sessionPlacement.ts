import { atom } from "jotai";
import type { OpenPaneResult } from "@/lib/paneLayout";
import type { SessionPlacement } from "@/lib/sessionOpenIntent";
import type { Session } from "./workspace";

export const openSessionAction = atom(
  null,
  (
    _get,
    _set,
    _args: { sessionId: string; placement: SessionPlacement; capacity: number },
  ): OpenPaneResult => "focused",
);

export const addAndPlaceSessionAction = atom(
  null,
  (_get, _set, _args: { session: Session; placement: SessionPlacement; capacity: number }) => {},
);

export const moveSessionToTabAction = atom(null, (_get, _set, _sessionId: string): boolean => false);
