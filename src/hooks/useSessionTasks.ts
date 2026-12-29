import { useEffect } from "react";
import { useStore } from "jotai";
import { invoke } from "@/lib/tauri";
import type { Task } from "@/lib/types";
import { taskMapAtom } from "@/stores/tasks";

/// `tasks:update` only carries what changes from now on, so the tasks a session already had come
/// from the database. The caller has to be always mounted: the count shows with the drawer closed.
export function useLoadSessionTasks(sessionId: string | null): void {
  const store = useStore();
  useEffect(() => {
    if (!sessionId || sessionId in store.get(taskMapAtom)) return;
    const keep = (loaded: Task[]) =>
      store.set(taskMapAtom, (prev) =>
        // A live update that arrived while the query ran is newer than its answer.
        sessionId in prev ? prev : { ...prev, [sessionId]: loaded },
      );
    invoke<Task[]>("get_tasks", { sessionId })
      .then(keep)
      .catch(() => keep([]));
  }, [sessionId, store]);
}
