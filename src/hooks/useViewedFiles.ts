import { useEffect, useMemo, useRef } from "react";
import { atom, useAtomValue, useSetAtom } from "jotai";
import { listen } from "@/lib/tauri";
import { refreshViewedAtom, selectViewed, type ViewedMark } from "@/stores/viewedFiles";

const CHECK_INTERVAL_MS = 10_000;

/// `revision` asks for one more check when it changes, as after a refresh of the list that owns `paths`.
export function useViewedFiles(sessionId: string, paths: string[], revision?: unknown): void {
  const refresh = useSetAtom(refreshViewedAtom);
  const asked = [...new Set(paths)];
  const askedRef = useRef(asked);
  askedRef.current = asked;
  const setKey = JSON.stringify([...asked].sort());
  const empty = asked.length === 0;

  useEffect(() => {
    if (!empty) void refresh({ sessionId, paths: askedRef.current });
  }, [refresh, sessionId, setKey, empty, revision]);

  useEffect(() => {
    if (empty) return;
    let active = true;
    const check = () => {
      if (active) void refresh({ sessionId, paths: askedRef.current });
    };
    const registration = listen("files:modified", check);
    const id = setInterval(check, CHECK_INTERVAL_MS);
    return () => {
      active = false;
      void registration.then((unlisten) => unlisten()).catch(() => {});
      clearInterval(id);
    };
  }, [refresh, sessionId, empty]);
}

export function useViewedMark(sessionId: string, path: string): ViewedMark | undefined {
  return useAtomValue(
    useMemo(() => atom((get) => selectViewed(get, sessionId, path)), [sessionId, path]),
  );
}
