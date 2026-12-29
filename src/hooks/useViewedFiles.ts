import { useEffect, useMemo, useRef } from "react";
import { atom, useAtomValue, useSetAtom } from "jotai";
import { listen } from "@/lib/tauri";
import { refreshViewedAtom, selectViewed, type ViewedMark } from "@/stores/viewedFiles";

const CHECK_INTERVAL_MS = 10_000;

/// A list with its own refresh passes a `revision` that changes with each one. It then drives the
/// checks alone: a timer and a listener here would double each of them.
export function useViewedFiles(sessionId: string, paths: string[], revision?: unknown): void {
  const refresh = useSetAtom(refreshViewedAtom);
  const asked = [...new Set(paths)];
  const askedRef = useRef(asked);
  askedRef.current = asked;
  const setKey = JSON.stringify([...asked].sort());
  const empty = asked.length === 0;
  const driven = revision !== undefined;

  useEffect(() => {
    if (!empty) void refresh({ sessionId, paths: askedRef.current });
  }, [refresh, sessionId, setKey, empty, revision]);

  useEffect(() => {
    if (empty || driven) return;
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
  }, [refresh, sessionId, empty, driven]);
}

export function useViewedMark(sessionId: string, path: string): ViewedMark | undefined {
  return useAtomValue(
    useMemo(() => atom((get) => selectViewed(get, sessionId, path)), [sessionId, path]),
  );
}
