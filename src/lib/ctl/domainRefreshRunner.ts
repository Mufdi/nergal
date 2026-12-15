import type { createStore } from "jotai";
import { invoke } from "@/lib/tauri";
import { taskMapAtom } from "@/stores/tasks";
import { gitHeaderMapAtom, gitInfoMapAtom, localBranchesCacheAtom, refreshGitInfoAtom } from "@/stores/git";
import { loadLocalBranches } from "@/stores/localBranchesLoader";
import { defaultPlanState, planStateMapAtom } from "@/stores/plan";
import { specAnnotationMapAtom } from "@/stores/annotations";
import type { Task } from "@/lib/types";
import { applyAnnotationRefresh, parseAnnotationRows, type AnnotationRow } from "./annotationRefresh";
import { refreshPlan, type DomainChangedEvent, type RefreshAction } from "./domainRefresh";

type Store = ReturnType<typeof createStore>;

async function run(store: Store, action: RefreshAction): Promise<void> {
  switch (action.kind) {
    case "git": {
      await store.set(refreshGitInfoAtom, action.sessionId);
      const info = store.get(gitInfoMapAtom)[action.sessionId];
      if (info) {
        store.set(gitHeaderMapAtom, (prev) => ({
          ...prev,
          [action.sessionId]: { branch: info.branch, ahead: info.ahead, fetchedAt: Date.now() },
        }));
      }
      return;
    }
    case "tasks": {
      const tasks = await invoke<Task[]>("get_tasks", { sessionId: action.sessionId });
      store.set(taskMapAtom, (prev) => ({ ...prev, [action.sessionId]: tasks }));
      return;
    }
    case "annotations":
      if (action.scope === "plan") {
        const rows = await invoke<AnnotationRow[]>("get_annotations", { sessionId: action.sessionId });
        applyAnnotationRefresh(
          store,
          { kind: "plan", sessionId: action.sessionId },
          parseAnnotationRows(rows),
          { cleared: action.cleared, deletedId: action.deletedId },
        );
        return;
      }
      // A session-scoped event changed plan notes only; spec events always name their key.
      if (!action.specKey && action.sessionId) return;
      const specPaths = action.specKey ? [action.specKey] : Object.keys(store.get(specAnnotationMapAtom));
      for (const specPath of specPaths) {
        const rows = await invoke<AnnotationRow[]>("get_spec_annotations", { specKey: specPath });
        applyAnnotationRefresh(store, { kind: "spec", specPath }, parseAnnotationRows(rows), {
          cleared: action.cleared && (action.specKey !== undefined || rows.length === 0),
          deletedId: action.deletedId,
        });
      }
      return;
    case "plans": {
      const plan = await invoke<{ path: string; content: string } | null>("get_plan", {
        sessionId: action.sessionId,
      });
      if (!plan) return;
      store.set(planStateMapAtom, (prev) => {
        const current = prev[action.sessionId] ?? defaultPlanState;
        if (current.original === plan.content && current.path === plan.path) return prev;
        return {
          ...prev,
          [action.sessionId]: { ...current, content: plan.content, original: plan.content, path: plan.path },
        };
      });
      return;
    }
    case "branches": {
      const rows = await loadLocalBranches(action.workspaceId, { fresh: true });
      store.set(localBranchesCacheAtom, (prev) => ({ ...prev, [action.workspaceId]: rows }));
      return;
    }
  }
}

export async function applyDomainChanged(store: Store, event: DomainChangedEvent): Promise<void> {
  await Promise.all(
    refreshPlan(event).map((action) =>
      run(store, action).catch((err) => console.warn("[ctl] domain refresh failed:", action.kind, err)),
    ),
  );
}
