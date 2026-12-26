import type { UnlistenFn } from "@tauri-apps/api/event";
import type { Store } from "jotai/vanilla/store";
import { listen } from "@/lib/tauri";
import { toastsAtom } from "./toast";

/// Mirrors `worktree::include::Notice`; `skipped` holds only the first names.
interface IncludeNotice {
  worktree: string;
  skipped: { path: string; reason: string }[];
  total: number;
  problem?: string;
}

function textOf({ worktree, skipped, total, problem }: IncludeNotice) {
  if (problem) return { message: `Files not copied to ${worktree}`, description: problem };
  const names = skipped.map(({ path, reason }) => `${path} (${reason})`);
  if (total > skipped.length) names.push(`and ${total - skipped.length} more`);
  return {
    message: `${total} ${total === 1 ? "item" : "items"} not copied to ${worktree}`,
    description: names.join(", "),
  };
}

export function setupWorktreeIncludeListener(store: Store): Promise<UnlistenFn> {
  return listen<IncludeNotice>("worktree:include-skipped", (notice) => {
    store.set(toastsAtom, {
      id: `worktree-include:${notice.worktree}`,
      type: "info",
      ...textOf(notice),
    });
  });
}
