import { useEffect } from "react";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { focusZoneAtom } from "@/stores/shortcuts";

const ROW = "[data-focus-zone='sidebar'] [data-nav-item]";

function deleteButton(row: HTMLElement): HTMLElement | null {
  return (
    row.querySelector<HTMLElement>('[aria-label="Delete"]') ??
    row.querySelector<HTMLElement>('[aria-label="Remove workspace"]')
  );
}

/// `D` and `R` on a sidebar row. The listener is global because the focus stays in another panel
/// while the mouse is over a row.
export function useSidebarRowKeys(): void {
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (e.key !== "d" && e.key !== "D" && e.key !== "r" && e.key !== "R") return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) return;
      if (target?.closest('[role="menu"]')) return;
      // The key continues a leader chord, which the dispatcher consumes after this listener.
      if (appStore.get(leaderPendingAtom) !== null) return;
      const isDelete = e.key === "d" || e.key === "D";
      const hovered = document.querySelectorAll<HTMLElement>(`${ROW}:hover`);
      const mouseRow = hovered[hovered.length - 1];
      if (isDelete && mouseRow) {
        // Consumed whatever the row offers: other panels act on a bare `D` too, and the worktree
        // gate listens on `window` in this same phase.
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.repeat) deleteButton(mouseRow)?.click();
        return;
      }
      // The selected-row fallback is only valid while the sidebar is the
      // active zone — `data-nav-selected` persists after the user moves on,
      // and a stale match here would steal "d"/"r" from other panels (a
      // stash drop used to open the delete-session modal, BUG-03 v0.2.0).
      // The atom can be set to "sidebar" again while the activity drawer keeps the DOM focus, and
      // its task list has a D of its own.
      const inDrawer = !!target?.closest("[data-focus-zone='activity']");
      const row =
        mouseRow ??
        (!inDrawer && appStore.get(focusZoneAtom) === "sidebar"
          ? document.querySelector<HTMLElement>(`${ROW}[data-nav-selected='true']`)
          : null);
      if (!row) return;
      const action = isDelete ? deleteButton(row) : row.querySelector<HTMLElement>('[aria-label="Rename"]');
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      if (isDelete && e.repeat) return;
      action.click();
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
}
